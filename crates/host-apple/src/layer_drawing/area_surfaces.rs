use std::time::Instant;

use drawing::{DisplayItem, DisplayList, FrameRenderer, FrameSize, Group, LaidPlatformView};
use drawing_skia::{
    GraphicsCardRenderer, MetalTexture, SurfaceFault, SurfaceSplitter, UpperSurface,
};
use geometry::{Rect, Scale, Size, Vector, device_pixels_nearest};
use host_shared::LayerDrawingParts;
use objc2::rc::Retained;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_quartz_core::CAMetalLayer;

use super::{
    CommandBuffer, Drawable, DrawnOntoSurfaces, NotPresented, adding_its_time_to, fit_layer,
    next_texture, present, presenting_layer,
};
use crate::kept_surfaces_to_draw_on;

/// The Metal layers that what the app draws in one area, such as the app area or a platform sheet, goes onto around the
/// platform's views (`docs/design/native-views.md`, "Surfaces").
///
/// The main surface is as large as the area. The upper ones are made as frames need them and used again. They are
/// see-through, and the caller puts each in a view of its own over the platform's views it lies over.
pub struct AreaSurfaces {
    main: Retained<CAMetalLayer>,
    upper: Vec<UpperLayer>,
    splitter: SurfaceSplitter,
    views: Vec<LaidPlatformView>,
    faults: Vec<SurfaceFault>,
}

struct UpperLayer {
    layer: Retained<CAMetalLayer>,
    size: FrameSize,
    views_under: Option<usize>,
}

/// An upper surface that the last frame presented is drawn onto.
#[derive(Clone, Copy, Debug)]
pub struct UpperSurfaceShown<'surfaces> {
    /// The layer it is, placed in the coordinates of the area.
    pub layer: &'surfaces CAMetalLayer,
    /// The platform's views it lies over, from back to front. The area's others lie over it.
    pub views_under: &'surfaces [LaidPlatformView],
}

/// What is drawn in an area, and how large the area is.
pub(super) struct AreaDrawing<'frame> {
    pub display_list: &'frame DisplayList,
    pub size: Size,
    pub scale: Scale,
    pub pixels: FrameSize,
}

pub(super) struct Presented {
    pub command_buffer: CommandBuffer,
    pub main_texture: MetalTexture,
    pub drawn: DrawnOntoSurfaces,
}

struct UpperDrawn {
    kept: Option<usize>,
    layer: UpperLayer,
    rect: Rect,
    drawable: Drawable,
}

impl std::fmt::Debug for AreaSurfaces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AreaSurfaces")
            .field("views", &self.views)
            .finish_non_exhaustive()
    }
}

impl AreaSurfaces {
    pub(super) fn new(renderer: &GraphicsCardRenderer, opaque: bool) -> Self {
        let main = presenting_layer(renderer);
        main.setOpaque(opaque);
        Self {
            main,
            upper: Vec::new(),
            splitter: SurfaceSplitter::default(),
            views: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// The main surface's layer, under every platform view, for a view to hold.
    #[must_use]
    pub fn main(&self) -> &CAMetalLayer {
        &self.main
    }

    /// The upper surfaces of the last frame presented. Two over the same views are ordered by their layers' `zPosition`.
    pub fn upper(&self) -> impl Iterator<Item = UpperSurfaceShown<'_>> {
        self.upper.iter().filter_map(|upper| {
            Some(UpperSurfaceShown {
                layer: &upper.layer,
                views_under: self.views.get(..upper.views_under?)?,
            })
        })
    }

    /// Draws `area` onto the surfaces it needs, and presents them all with one commit. Nothing changes on any of them
    /// unless every one was drawn.
    pub(super) fn draw(
        &mut self,
        renderer: &mut GraphicsCardRenderer,
        area: &AreaDrawing<'_>,
        keep_readable: bool,
    ) -> Result<Presented, NotPresented> {
        let mut parts = LayerDrawingParts::default();
        let splitting_started = Instant::now();
        let split = (area.display_list.holds_slot())
            .then(|| (self.splitter).split(area.display_list, area.size, area.scale));
        let splitting = splitting_started.elapsed();
        let on_main = split
            .as_ref()
            .map_or(area.display_list, |split| &split.main);
        fit_layer(&self.main, area.scale, area.pixels);
        let (drawable, mut main_texture) =
            adding_its_time_to(&mut parts.waiting_for_drawables, || {
                next_texture(&self.main)
            })?;
        main_texture.keep_readable(keep_readable);
        adding_its_time_to(&mut parts.drawing_commands, || {
            draw_onto(renderer, on_main, area.scale, &mut main_texture)
        })?;
        let split = split.unwrap_or_default();
        let upper = self.draw_upper(renderer, split.upper, area.scale, &mut parts)?;
        let drawables: Vec<&Drawable> = std::iter::once(&drawable)
            .chain(upper.iter().map(|upper| &upper.drawable))
            .collect();
        let command_buffer = adding_its_time_to(&mut parts.waiting_until_scheduled, || {
            present(renderer, &drawables)
        })?;
        let surfaces = drawables.len();
        self.show_upper(upper);
        self.views = split.views;
        let faults_before = std::mem::replace(&mut self.faults, split.faults);
        let new_faults = (self.faults.iter().copied())
            .filter(|fault| !faults_before.contains(fault))
            .collect();
        Ok(Presented {
            command_buffer,
            main_texture,
            drawn: DrawnOntoSurfaces {
                surfaces,
                splitting,
                parts,
                new_faults,
            },
        })
    }

    fn draw_upper(
        &self,
        renderer: &mut GraphicsCardRenderer,
        wanted: Vec<UpperSurface>,
        scale: Scale,
        parts: &mut LayerDrawingParts,
    ) -> Result<Vec<UpperDrawn>, NotPresented> {
        let kept_sizes: Vec<FrameSize> = self.upper.iter().map(|upper| upper.size).collect();
        let sizes: Vec<FrameSize> = (wanted.iter())
            .map(|surface| device_pixels_of(surface.rect.size, scale))
            .collect();
        let kept = kept_surfaces_to_draw_on(&kept_sizes, &sizes);
        (wanted.into_iter().zip(sizes).zip(kept))
            .map(|((surface, size), kept)| {
                let layer = kept.map_or_else(
                    || see_through_layer(renderer),
                    |kept| self.upper[kept].layer.clone(),
                );
                fit_layer(&layer, scale, size);
                let (drawable, mut texture) =
                    adding_its_time_to(&mut parts.waiting_for_drawables, || next_texture(&layer))?;
                let from_its_corner = moved_to_the_corner(surface.display_list, surface.rect);
                adding_its_time_to(&mut parts.drawing_commands, || {
                    draw_onto(renderer, &from_its_corner, scale, &mut texture)
                })?;
                Ok(UpperDrawn {
                    kept,
                    layer: UpperLayer {
                        layer,
                        size,
                        views_under: Some(surface.views_under),
                    },
                    rect: surface.rect,
                    drawable,
                })
            })
            .collect()
    }

    fn show_upper(&mut self, drawn: Vec<UpperDrawn>) {
        for upper in &mut self.upper {
            upper.views_under = None;
        }
        let mut depth = 0.0;
        for UpperDrawn {
            kept,
            layer: upper,
            rect,
            ..
        } in drawn
        {
            upper.layer.setFrame(CGRect::new(
                CGPoint::new(f64::from(rect.origin.x), f64::from(rect.origin.y)),
                CGSize::new(f64::from(rect.size.width), f64::from(rect.size.height)),
            ));
            upper.layer.setZPosition(depth);
            depth += 1.0;
            match kept {
                Some(kept) => self.upper[kept] = upper,
                None => self.upper.push(upper),
            }
        }
        for upper in &self.upper {
            upper.layer.setHidden(upper.views_under.is_none());
        }
    }
}

/// How many device pixels wide and tall `size` is at `scale`.
pub(super) fn device_pixels_of(size: Size, scale: Scale) -> FrameSize {
    let device_pixels = |points: f32| device_pixels_nearest(f64::from(points), f64::from(scale.0));
    FrameSize {
        width: device_pixels(size.width),
        height: device_pixels(size.height),
    }
}

/// Draws `display_list` at `scale` onto `texture`.
pub(super) fn draw_onto(
    renderer: &mut GraphicsCardRenderer,
    display_list: &DisplayList,
    scale: Scale,
    texture: &mut MetalTexture,
) -> Result<(), NotPresented> {
    renderer
        .draw_frame(display_list, scale, texture)
        .map_err(NotPresented::NotDrawn)
}

fn see_through_layer(renderer: &GraphicsCardRenderer) -> Retained<CAMetalLayer> {
    let layer = presenting_layer(renderer);
    layer.setOpaque(false);
    layer
}

fn moved_to_the_corner(display_list: DisplayList, rect: Rect) -> DisplayList {
    let mut moved = DisplayList::new();
    let to_the_corner = Vector::new(-rect.origin.x, -rect.origin.y);
    moved.push(DisplayItem::Group(
        Group::new(display_list).moved(to_the_corner),
    ));
    moved
}
