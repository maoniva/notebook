mod list_parts;
mod upper_surfaces;

use drawing::{DisplayList, LaidPlatformView, PlatformView};
use geometry::{Point, Rect, Scale, Size, pixels_from_whole, whole_pixels_at_least};
use skia_safe::{ClipOp, IRect};

use crate::display_list_drawing::skia_rect;
use crate::ink_bounds::{ink_bounds_of, whole_pixels_around};
use crate::typefaces::Typefaces;
use list_parts::{ListParts, OnSurface, SurfaceUnit};
use upper_surfaces::UpperSurfaces;

const POINTS_A_SURFACE_SIDE_IS_ROUNDED_UP_TO: f32 = 64.0;
const POINTS_A_SELECTION_HANDLE_REACHES_PAST_THE_TEXT: f32 = 32.0;

/// Splits the display list of an area onto the surfaces it needs around the platform's views.
///
/// It goes by the rules of `docs/design/native-views.md`, "Surfaces". It keeps the typefaces it measures glyphs with
/// between frames, from the first list with a slot on.
///
/// iOS, the only platform with selection views so far, places them itself, whole, whatever clips or fades their slot,
/// and their handles reach past the text. So what is drawn within that reach of the slot's whole rectangle lies over
/// them.
#[derive(Debug, Default)]
pub struct SurfaceSplitter {
    typefaces: Option<Typefaces>,
}

/// The drawing of a display list on the surfaces it needs, none of which holds a platform view slot.
///
/// Laid over one another from back to front, with the platform's views between them, they show what the whole list
/// does: the main surface, then the first view, then the upper surfaces over that one view, then the second view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitOntoSurfaces {
    /// What is drawn onto the main surface, which is as large as the area and lies under every platform view.
    pub main: DisplayList,
    /// The platform's views, from back to front.
    pub views: Vec<LaidPlatformView>,
    /// The upper surfaces, from back to front.
    pub upper: Vec<UpperSurface>,
    /// What the surfaces cannot do as the design asks, for a debug build to report.
    pub faults: Vec<SurfaceFault>,
}

/// A surface over at least one of the platform's views.
#[derive(Clone, Debug, PartialEq)]
pub struct UpperSurface {
    /// How many of the platform's views, counted from the back, it lies over. The rest lie over it.
    pub views_under: usize,
    /// Where it lies in the area. Its corner is on a whole device pixel. It may reach past the area's edges.
    pub rect: Rect,
    /// What is drawn onto it, in the coordinates of the area.
    pub display_list: DisplayList,
}

/// Something about a frame that its surfaces cannot do as the design asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceFault {
    /// A group that fades is drawn in parts on several surfaces, so where the parts overlap the one behind shows
    /// through.
    GroupFadedInParts,
    /// There are more upper surfaces than a frame may have, and no two lie over the same views, so none are joined.
    MoreSurfacesThanAllowed,
}

impl SurfaceSplitter {
    /// Splits `display_list`, drawn in an area of `area` at `scale`, onto the surfaces it needs.
    pub fn split(
        &mut self,
        display_list: &DisplayList,
        area: Size,
        scale: Scale,
    ) -> SplitOntoSurfaces {
        if !display_list.holds_slot() {
            return SplitOntoSurfaces {
                main: display_list.clone(),
                ..SplitOntoSurfaces::default()
            };
        }
        let views = display_list.slots();
        let parts = self.parts_of(display_list, area, scale);
        let upper = upper_surfaces_of(&parts.units, &views, scale);
        let surface_of_units = upper.surface_of_units(parts.units.len());
        let mut faults = Vec::new();
        if parts.fades_across_surfaces(&surface_of_units) {
            faults.push(SurfaceFault::GroupFadedInParts);
        }
        if upper.are_too_many() {
            faults.push(SurfaceFault::MoreSurfacesThanAllowed);
        }
        SplitOntoSurfaces {
            main: parts.drawn_on(OnSurface::Main, display_list, &surface_of_units),
            upper: (upper.back_to_front().iter().enumerate())
                .map(|(index, surface)| UpperSurface {
                    views_under: surface.views_under,
                    rect: rect_of_surface(surface.ink, &upper, scale),
                    display_list: parts.drawn_on(
                        OnSurface::Upper(index),
                        display_list,
                        &surface_of_units,
                    ),
                })
                .collect(),
            views,
            faults,
        }
    }

    fn parts_of(&mut self, display_list: &DisplayList, area: Size, scale: Scale) -> ListParts {
        let mut parts = ListParts::default();
        ink_bounds_of(self.typefaces.get_or_insert_default(), |gathering| {
            let canvas = gathering.canvas();
            canvas.scale((scale.0, scale.0));
            canvas.clip_rect(
                skia_rect(Rect::new(Point::default(), area)),
                ClipOp::Intersect,
                true,
            );
            parts = ListParts::read(display_list, gathering);
        });
        parts
    }
}

fn upper_surfaces_of(
    units: &[SurfaceUnit],
    views: &[LaidPlatformView],
    scale: Scale,
) -> UpperSurfaces {
    let views: Vec<Option<IRect>> = (views.iter())
        .map(|view| device_pixels_shown(view, scale))
        .collect();
    let size_step = whole_pixels_at_least(POINTS_A_SURFACE_SIDE_IS_ROUNDED_UP_TO * scale.0).max(1);
    let mut upper = UpperSurfaces::sized_in_steps_of(size_step);
    for (index, unit) in units.iter().enumerate() {
        if let Some(ink) = unit.ink {
            upper.place(index, ink, &views[..unit.slots_before]);
        }
    }
    upper.join_near_ones_and_those_past_the_limit();
    upper
}

fn device_pixels_shown(view: &LaidPlatformView, scale: Scale) -> Option<IRect> {
    let place = match &view.view {
        PlatformView::SelectionViews => with_the_reach_of_handles(view.place.rect),
        PlatformView::PasteControl(_) | PlatformView::SegmentedControl(_) if view.opacity == 0 => {
            return None;
        }
        PlatformView::PasteControl(_) | PlatformView::SegmentedControl(_) => view.place.shown()?,
    };
    let shown = place
        .scaled(view.scaling)
        .scaled(geometry::Scaling::new(Point::default(), scale.0));
    Some(whole_pixels_around(skia_rect(shown)))
}

fn with_the_reach_of_handles(text: Rect) -> Rect {
    let reach = POINTS_A_SELECTION_HANDLE_REACHES_PAST_THE_TEXT;
    Rect::new(
        Point::new(text.origin.x - reach, text.origin.y - reach),
        Size::new(
            reach.mul_add(2.0, text.size.width),
            reach.mul_add(2.0, text.size.height),
        ),
    )
}

fn rect_of_surface(ink: IRect, upper: &UpperSurfaces, scale: Scale) -> Rect {
    let points = |device_pixels: i32| pixels_from_whole(device_pixels) / scale.0;
    let (width, height) = upper.size_that_holds(&ink);
    Rect::new(
        Point::new(points(ink.left), points(ink.top)),
        Size::new(points(width), points(height)),
    )
}
