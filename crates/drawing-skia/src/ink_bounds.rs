use drawing::{DisplayItem, DisplayList, GlyphRun, Path, PathStep, RoundedRectShadow};
use geometry::{Point, whole_pixels_at_least, whole_pixels_at_most};
use skia_safe::{Canvas, IRect, PictureRecorder, Rect};

use crate::display_list_drawing::{
    clip_to, enter_coordinates_of, font_of, glyphs_and_places, skia_rect,
};
use crate::typefaces::Typefaces;

const FARTHEST_INK: f32 = 1_048_576.0;
const BLUR_DEVIATIONS_TO_CLEAR: f32 = 3.0;
const DEVICE_PIXELS_ROUND_A_SHADOW: f32 = 4.0;
const DEVICE_PIXELS_ROUND_A_GLYPH: f32 = 2.0;
const DEVICE_PIXELS_ROUND_A_PATH: f32 = 1.0;
const DEVICE_PIXELS_ROUND_A_FILL_BETWEEN_PIXELS: f32 = 1.0;

struct Ink {
    rect: Rect,
    margin: Margin,
}

#[derive(Clone, Copy)]
enum Margin {
    DevicePixels(f32),
    DevicePixelsUnlessOnWholePixels(f32),
}

/// Gathers the device pixels that the items added to it may draw on, each as its canvas places it then.
pub struct InkGathering<'gathering> {
    canvas: &'gathering Canvas,
    typefaces: &'gathering mut Typefaces,
    bounds: Option<IRect>,
}

/// The device pixels that the items `add` adds to the gathering may draw on, or `None` when they draw nothing.
pub fn ink_bounds_of(
    typefaces: &mut Typefaces,
    add: impl FnOnce(&mut InkGathering<'_>),
) -> Option<IRect> {
    let mut recorder = PictureRecorder::new();
    let everywhere = Rect::new(-FARTHEST_INK, -FARTHEST_INK, FARTHEST_INK, FARTHEST_INK);
    let mut gathering = InkGathering {
        canvas: recorder.begin_recording(everywhere, false),
        typefaces,
        bounds: None,
    };
    add(&mut gathering);
    gathering.bounds
}

impl<'gathering> InkGathering<'gathering> {
    /// The canvas that places what is added next.
    pub const fn canvas(&self) -> &'gathering Canvas {
        self.canvas
    }

    /// The device pixels that `item` may draw on where the canvas places it now, or `None` when it draws nothing. It is
    /// not added to the gathering.
    pub fn ink_of_alone(&mut self, item: &DisplayItem) -> Option<IRect> {
        let gathered = self.bounds.take();
        self.add_item(item);
        std::mem::replace(&mut self.bounds, gathered)
    }

    /// Adds every item of `display_list`.
    pub fn add_items(&mut self, display_list: &DisplayList) {
        for item in display_list.items() {
            self.add_item(item);
        }
    }

    /// Adds `item`.
    pub fn add_item(&mut self, item: &DisplayItem) {
        match item {
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                self.canvas.save();
                clip_to(self.canvas, *rect, *corner_radius);
                self.add_items(items);
                self.canvas.restore();
            }
            DisplayItem::Group(group) if group.opacity == 0 => {}
            DisplayItem::Group(group) => {
                self.canvas.save();
                enter_coordinates_of(self.canvas, group);
                self.add_items(&group.items);
                self.canvas.restore();
            }
            drawn => {
                let ink = ink_of(drawn, self.typefaces)
                    .and_then(|ink| device_pixels_of(self.canvas, &ink))
                    .filter(|ink| !ink.is_empty());
                if let Some(ink) = ink {
                    let joined = |bounds| IRect::join(&bounds, &ink);
                    self.bounds = Some(self.bounds.map_or(ink, joined));
                }
            }
        }
    }
}

fn device_pixels_of(canvas: &Canvas, ink: &Ink) -> Option<IRect> {
    let to_device = canvas.local_to_device_as_3x3();
    let (mapped, _) = to_device.map_rect(ink.rect);
    let on_whole_pixels = to_device.is_scale_translate() && mapped == Rect::from(mapped.round());
    let margin = match ink.margin {
        Margin::DevicePixelsUnlessOnWholePixels(_) if on_whole_pixels => 0.0,
        Margin::DevicePixels(margin) | Margin::DevicePixelsUnlessOnWholePixels(margin) => margin,
    };
    let device_rect = mapped.with_outset((margin, margin));
    IRect::intersect(
        &whole_pixels_around(device_rect),
        &canvas.device_clip_bounds()?,
    )
}

/// The smallest rectangle of whole pixels that holds `rect`.
pub fn whole_pixels_around(rect: Rect) -> IRect {
    IRect::new(
        whole_pixels_at_most(rect.left),
        whole_pixels_at_most(rect.top),
        whole_pixels_at_least(rect.right),
        whole_pixels_at_least(rect.bottom),
    )
}

fn ink_of(drawn: &DisplayItem, typefaces: &mut Typefaces) -> Option<Ink> {
    match drawn {
        DisplayItem::FillRect { rect, .. }
        | DisplayItem::FillRectFadingDown { rect, .. }
        | DisplayItem::FillRoundedRect { rect, .. } => Some(Ink {
            rect: skia_rect(*rect),
            margin: Margin::DevicePixelsUnlessOnWholePixels(
                DEVICE_PIXELS_ROUND_A_FILL_BETWEEN_PIXELS,
            ),
        }),
        DisplayItem::RoundedRectShadow(shadow) => Some(shadow_ink(shadow)),
        DisplayItem::GlyphRun(glyph_run) => glyph_ink(glyph_run, typefaces),
        DisplayItem::StrokeRoundedRect { rect, width, .. } => Some(Ink {
            rect: skia_rect(*rect).with_outset((width / 2.0, width / 2.0)),
            margin: Margin::DevicePixels(DEVICE_PIXELS_ROUND_A_PATH),
        }),
        DisplayItem::StrokePath { path, width, .. } => path_ink(path, width / 2.0),
        DisplayItem::FillPath { path, .. } => path_ink(path, 0.0),
        DisplayItem::Clip { .. } | DisplayItem::Group(_) | DisplayItem::PlatformViewSlot(_) => None,
    }
}

fn shadow_ink(shadow: &RoundedRectShadow) -> Ink {
    let reach = shadow.blur_deviation * BLUR_DEVIATIONS_TO_CLEAR;
    Ink {
        rect: skia_rect(shadow.rect)
            .with_offset((0.0, shadow.drop))
            .with_outset((reach, reach)),
        margin: Margin::DevicePixels(DEVICE_PIXELS_ROUND_A_SHADOW),
    }
}

fn glyph_ink(glyph_run: &GlyphRun, typefaces: &mut Typefaces) -> Option<Ink> {
    let font = font_of(typefaces, glyph_run)?;
    let (glyph_ids, places) = glyphs_and_places(glyph_run);
    let mut glyph_bounds = vec![Rect::default(); glyph_ids.len()];
    font.get_bounds(&glyph_ids, &mut glyph_bounds, None);
    let rect = glyph_bounds
        .into_iter()
        .zip(places)
        .filter(|(bounds, _)| !bounds.is_empty())
        .map(|(bounds, place)| {
            bounds.with_offset((glyph_run.origin.x + place.x, glyph_run.origin.y + place.y))
        })
        .reduce(Rect::join2)?;
    Some(Ink {
        rect,
        margin: Margin::DevicePixels(DEVICE_PIXELS_ROUND_A_GLYPH),
    })
}

fn path_ink(path: &Path, reach: f32) -> Option<Ink> {
    let point = |point: Point| Rect::new(point.x, point.y, point.x, point.y);
    let rect = path
        .steps()
        .iter()
        .flat_map(|step| match *step {
            PathStep::MoveTo(to) | PathStep::LineTo(to) => vec![to],
            PathStep::CubicTo(first, second, to) => vec![first, second, to],
        })
        .map(point)
        .reduce(|bounds, point| {
            Rect::new(
                bounds.left.min(point.left),
                bounds.top.min(point.top),
                bounds.right.max(point.right),
                bounds.bottom.max(point.bottom),
            )
        })?;
    Some(Ink {
        rect: rect.with_outset((reach, reach)),
        margin: Margin::DevicePixels(DEVICE_PIXELS_ROUND_A_PATH),
    })
}
