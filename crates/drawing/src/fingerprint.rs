use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use geometry::{Point, Rect, Scaling, Vector};

use crate::{
    ClippedPlace, DisplayItem, FontData, GlyphRun, Group, Layer, Path, PathStep,
    PlatformPasteControl, PlatformViewSlot, RoundedRectShadow,
};

impl Group {
    /// A number that tells what the group draws from what another does without keeping either: the same for two groups
    /// that draw the same pixels from the same items, and another for any two that differ, but for a chance too small
    /// to plan for.
    ///
    /// It leaves out what a renderer draws nothing from: glyph runs' labels, and the content numbers and covered
    /// rectangles of layer groups, which change for a view set up anew though it draws what the last one did. A font
    /// counts by where its shared bytes lie, so a fingerprint means nothing in another run of the program, nor once a font
    /// it counted is let go of, when another may take its place in memory.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        add_group(&mut hasher, self);
        hasher.finish()
    }
}

fn add_group(hasher: &mut impl Hasher, group: &Group) {
    let Group {
        offset,
        scaling,
        turn,
        opacity,
        layer,
        items,
    } = group;
    add_vector(hasher, *offset);
    add_scaling(hasher, *scaling);
    add_point(hasher, turn.about);
    add_number(hasher, turn.degrees);
    opacity.hash(hasher);
    layer.is_some().hash(hasher);
    if let Some(layer) = layer {
        add_layer(hasher, layer);
    }
    add_items(hasher, items.items());
}

fn add_layer(hasher: &mut impl Hasher, layer: &Layer) {
    let Layer {
        key,
        content_number: _content_number,
        covered: _covered,
    } = layer;
    key.hash(hasher);
}

fn add_items(hasher: &mut impl Hasher, items: &[DisplayItem]) {
    items.len().hash(hasher);
    for item in items {
        add_item(hasher, item);
    }
}

fn add_item(hasher: &mut impl Hasher, item: &DisplayItem) {
    std::mem::discriminant(item).hash(hasher);
    match item {
        DisplayItem::FillRect { rect, colour }
        | DisplayItem::FillRectFadingDown { rect, colour }
        | DisplayItem::FillRectFadingUp { rect, colour } => {
            add_rect(hasher, *rect);
            colour.hash(hasher);
        }
        DisplayItem::FillRoundedRect {
            rect,
            corner_radius,
            colour,
        } => {
            add_rect(hasher, *rect);
            add_number(hasher, *corner_radius);
            colour.hash(hasher);
        }
        DisplayItem::RoundedRectShadow(shadow) => add_shadow(hasher, shadow),
        DisplayItem::GlyphRun(run) => add_glyph_run(hasher, run),
        DisplayItem::StrokePath {
            path,
            width,
            colour,
        } => {
            add_path(hasher, path);
            add_number(hasher, *width);
            colour.hash(hasher);
        }
        DisplayItem::FillPath { path, colour } => {
            add_path(hasher, path);
            colour.hash(hasher);
        }
        DisplayItem::Clip {
            rect,
            corner_radius,
            items,
        } => {
            add_rect(hasher, *rect);
            add_number(hasher, *corner_radius);
            add_items(hasher, items.items());
        }
        DisplayItem::Group(group) => add_group(hasher, group),
        DisplayItem::PlatformViewSlot(slot) => add_slot(hasher, slot),
    }
}

fn add_slot(hasher: &mut impl Hasher, slot: &PlatformViewSlot) {
    std::mem::discriminant(slot).hash(hasher);
    match slot {
        PlatformViewSlot::SelectionViews(place) => add_clipped_place(hasher, place),
        PlatformViewSlot::PasteControl(control) => {
            let PlatformPasteControl {
                place,
                ink,
                fill,
                opacity,
                scaling,
                takes_presses,
            } = control;
            add_clipped_place(hasher, place);
            ink.hash(hasher);
            fill.hash(hasher);
            opacity.hash(hasher);
            add_scaling(hasher, *scaling);
            takes_presses.hash(hasher);
        }
    }
}

fn add_clipped_place(hasher: &mut impl Hasher, place: &ClippedPlace) {
    let ClippedPlace {
        rect,
        clip,
        clip_corner_radius,
    } = place;
    add_rect(hasher, *rect);
    add_rect(hasher, *clip);
    add_number(hasher, *clip_corner_radius);
}

fn add_scaling(hasher: &mut impl Hasher, scaling: Scaling) {
    add_point(hasher, scaling.about);
    add_number(hasher, scaling.factor);
}

fn add_shadow(hasher: &mut impl Hasher, shadow: &RoundedRectShadow) {
    let RoundedRectShadow {
        rect,
        corner_radius,
        drop,
        blur_deviation,
        colour,
    } = shadow;
    add_rect(hasher, *rect);
    add_number(hasher, *corner_radius);
    add_number(hasher, *drop);
    add_number(hasher, *blur_deviation);
    colour.hash(hasher);
}

fn add_glyph_run(hasher: &mut impl Hasher, run: &GlyphRun) {
    let GlyphRun {
        font,
        font_size,
        normalized_coords,
        colour,
        origin,
        glyphs,
        label: _label,
    } = run;
    add_font(hasher, font);
    add_number(hasher, *font_size);
    normalized_coords.hash(hasher);
    colour.hash(hasher);
    add_point(hasher, *origin);
    glyphs.len().hash(hasher);
    for glyph in glyphs.iter() {
        glyph.id.hash(hasher);
        add_point(hasher, glyph.place);
    }
}

fn add_font(hasher: &mut impl Hasher, font: &FontData) {
    Arc::as_ptr(font.shared_bytes()).cast::<()>().hash(hasher);
    font.bytes().len().hash(hasher);
    font.index().hash(hasher);
}

fn add_path(hasher: &mut impl Hasher, path: &Path) {
    path.steps().len().hash(hasher);
    for step in path.steps() {
        std::mem::discriminant(step).hash(hasher);
        match step {
            PathStep::MoveTo(to) | PathStep::LineTo(to) => add_point(hasher, *to),
            PathStep::CubicTo(first, second, to) => {
                add_point(hasher, *first);
                add_point(hasher, *second);
                add_point(hasher, *to);
            }
        }
    }
}

fn add_rect(hasher: &mut impl Hasher, rect: Rect) {
    add_point(hasher, rect.origin);
    add_number(hasher, rect.size.width);
    add_number(hasher, rect.size.height);
}

fn add_vector(hasher: &mut impl Hasher, vector: Vector) {
    add_number(hasher, vector.x);
    add_number(hasher, vector.y);
}

fn add_point(hasher: &mut impl Hasher, point: Point) {
    add_number(hasher, point.x);
    add_number(hasher, point.y);
}

fn add_number(hasher: &mut impl Hasher, number: f32) {
    let zero_without_a_sign = number + 0.0;
    zero_without_a_sign.to_bits().hash(hasher);
}
