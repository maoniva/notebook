use drawing::{DisplayItem, DisplayList, GlyphRun, Path, PathStep, RoundedRectShadow};
use geometry::{Point, Scale, whole_pixels_at_least, whole_pixels_at_most};
use skia_safe::{Canvas, IRect, M44, PictureRecorder, Rect};

use crate::display_list_drawing::{
    clip_to, enter_coordinates_of, font_of, glyphs_and_places, skia_rect,
};
use crate::frame_layers::{PlacedItem, enter};
use crate::typefaces::Typefaces;

const FARTHEST_INK: f32 = 1_048_576.0;
const BLUR_DEVIATIONS_TO_CLEAR: f32 = 3.0;
const DEVICE_PIXELS_ROUND_A_SHADOW: f32 = 4.0;
const DEVICE_PIXELS_ROUND_A_GLYPH: f32 = 2.0;
const DEVICE_PIXELS_ROUND_A_PATH: f32 = 1.0;

struct Ink {
    rect: Rect,
    device_pixels_round_it: f32,
}

/// The device pixels, at `scale` and counted from the layer's origin, that `items` may draw on, or `None` when they
/// draw nothing.
pub fn ink_bounds(
    items: &[PlacedItem<'_>],
    scale: Scale,
    typefaces: &mut Typefaces,
) -> Option<IRect> {
    let mut recorder = PictureRecorder::new();
    let canvas = canvas_without_an_edge(&mut recorder);
    canvas.scale((scale.0, scale.0));
    let mut bounds = None;
    for placed in items {
        canvas.save();
        enter(canvas, &placed.around);
        add_item(canvas, placed.item, typefaces, &mut bounds);
        canvas.restore();
    }
    bounds
}

/// The device pixels that `display_list` may draw on when a canvas places it with `to_device`, or `None` when it draws
/// nothing.
pub fn ink_bounds_on_device(
    display_list: &DisplayList,
    to_device: &M44,
    typefaces: &mut Typefaces,
) -> Option<IRect> {
    let mut recorder = PictureRecorder::new();
    let canvas = canvas_without_an_edge(&mut recorder);
    canvas.set_matrix(to_device);
    let mut bounds = None;
    add_items(canvas, display_list, typefaces, &mut bounds);
    bounds
}

fn canvas_without_an_edge(recorder: &mut PictureRecorder) -> &Canvas {
    let everywhere = Rect::new(-FARTHEST_INK, -FARTHEST_INK, FARTHEST_INK, FARTHEST_INK);
    recorder.begin_recording(everywhere, false)
}

fn add_items(
    canvas: &Canvas,
    display_list: &DisplayList,
    typefaces: &mut Typefaces,
    bounds: &mut Option<IRect>,
) {
    for item in display_list.items() {
        add_item(canvas, item, typefaces, bounds);
    }
}

fn add_item(
    canvas: &Canvas,
    item: &DisplayItem,
    typefaces: &mut Typefaces,
    bounds: &mut Option<IRect>,
) {
    match item {
        DisplayItem::Clip {
            rect,
            corner_radius,
            items,
        } => {
            canvas.save();
            clip_to(canvas, *rect, *corner_radius);
            add_items(canvas, items, typefaces, bounds);
            canvas.restore();
        }
        DisplayItem::Group(group) => {
            canvas.save();
            enter_coordinates_of(canvas, group);
            add_items(canvas, &group.items, typefaces, bounds);
            canvas.restore();
        }
        drawn => {
            let ink = ink_of(drawn, typefaces)
                .and_then(|ink| device_pixels_of(canvas, &ink))
                .filter(|ink| !ink.is_empty());
            if let Some(ink) = ink {
                *bounds = Some(bounds.map_or(ink, |bounds| IRect::join(&bounds, &ink)));
            }
        }
    }
}

fn device_pixels_of(canvas: &Canvas, ink: &Ink) -> Option<IRect> {
    let (mapped, _) = canvas.local_to_device_as_3x3().map_rect(ink.rect);
    let round_it = ink.device_pixels_round_it;
    let device_rect = mapped.with_outset((round_it, round_it));
    let whole_pixels = IRect::new(
        whole_pixels_at_most(device_rect.left),
        whole_pixels_at_most(device_rect.top),
        whole_pixels_at_least(device_rect.right),
        whole_pixels_at_least(device_rect.bottom),
    );
    IRect::intersect(&whole_pixels, &canvas.device_clip_bounds()?)
}

fn ink_of(drawn: &DisplayItem, typefaces: &mut Typefaces) -> Option<Ink> {
    match drawn {
        DisplayItem::FillRect { rect, .. }
        | DisplayItem::FillRectFadingDown { rect, .. }
        | DisplayItem::FillRectFadingUp { rect, .. }
        | DisplayItem::FillRoundedRect { rect, .. } => Some(Ink {
            rect: skia_rect(*rect),
            device_pixels_round_it: 0.0,
        }),
        DisplayItem::RoundedRectShadow(shadow) => Some(shadow_ink(shadow)),
        DisplayItem::GlyphRun(glyph_run) => glyph_ink(glyph_run, typefaces),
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
        device_pixels_round_it: DEVICE_PIXELS_ROUND_A_SHADOW,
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
        device_pixels_round_it: DEVICE_PIXELS_ROUND_A_GLYPH,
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
        device_pixels_round_it: DEVICE_PIXELS_ROUND_A_PATH,
    })
}
