use drawing::Colour;
use geometry::{Rect, Size};
use host_contract::{Appearance, Frame};
use interface_kit::Theme;

use crate::drawn_items::{DrawnItem, DrawnShape, SAME_PLACE_SLACK, drawn_items};
use crate::script::drawn_in_steps::{themes, written_rect};
use crate::script::steps::DrawnFill;

/// The rectangles of the fills among `items` in `colour`'s red, green and blue at any opacity, in drawing order.
pub fn fills_of(items: &[DrawnItem], colour: Colour) -> Vec<Rect> {
    items
        .iter()
        .filter(|item| {
            item.shape == DrawnShape::Fill
                && (item.colour.red, item.colour.green, item.colour.blue)
                    == (colour.red, colour.green, colour.blue)
        })
        .map(|item| item.bounds)
        .collect()
}

/// The rectangles of the fills among `items` that look like a caret: whole, in `ink`, `caret_width` wide and taller
/// than wide, in drawing order.
pub fn carets_of(items: &[DrawnItem], ink: Colour, caret_width: f32) -> Vec<Rect> {
    items
        .iter()
        .filter(|item| {
            item.shape == DrawnShape::Fill
                && item.colour == ink
                && (item.bounds.size.width - caret_width).abs() < SAME_PLACE_SLACK
                && item.bounds.size.height > caret_width
        })
        .map(|item| item.bounds)
        .collect()
}

/// The rectangles of the toolbars among `items`, in drawing order: each a rounded rectangle wholly in `row_fill`
/// drawn just after a shadow in `row_shadow` cast by the same rectangle, so neither fading in or out nor hidden.
pub fn toolbars_of(items: &[DrawnItem], row_fill: Colour, row_shadow: Colour) -> Vec<Rect> {
    items
        .windows(2)
        .filter(|pair| {
            let [shadow, bar] = pair else {
                return false;
            };
            matches!(shadow.shape, DrawnShape::Shadow { .. })
                && shadow.colour == row_shadow
                && matches!(bar.shape, DrawnShape::RoundedRect { .. })
                && bar.colour == row_fill
                && shadow.bounds == bar.bounds
        })
        .map(|pair| pair[1].bounds)
        .collect()
}

/// The raised fills of the chosen segments of segmented controls among `items`, in drawing order: each a rounded
/// rectangle in the fill `theme` gives one, as large as it lies inside a segment.
pub fn chosen_segments_of(items: &[DrawnItem], theme: &Theme) -> Vec<Rect> {
    let sizes = theme.sizes;
    let inside = |length: u16| f32::from(length - 2 * sizes.segment_on_inset);
    let size = Size::new(
        inside(sizes.segment_width),
        inside(sizes.segment_track_height),
    );
    items
        .iter()
        .filter(|item| {
            matches!(item.shape, DrawnShape::RoundedRect { .. })
                && item.colour == theme.segment_on_fill
                && same_place(Rect::new(item.bounds.origin, size), item.bounds)
        })
        .map(|item| item.bounds)
        .collect()
}

/// Whether `one` and `other` are the same rectangle, but for what rounding leaves.
pub fn same_place(one: Rect, other: Rect) -> bool {
    one.holds_within(other, SAME_PLACE_SLACK) && other.holds_within(one, SAME_PLACE_SLACK)
}

/// The colour the theme of `appearance` fills `fill` in.
pub const fn fill_colour(fill: DrawnFill, appearance: Appearance) -> Colour {
    let (notebook, _) = themes(appearance);
    match fill {
        DrawnFill::Selection => notebook.selection,
        DrawnFill::FoundWord => notebook.found_word,
    }
}

/// Checks that `frame` fills nothing in the colour of `fill`, inside clips, fades and scalings too.
pub fn check_no_fill_drawn(
    frame: Option<&Frame>,
    appearance: Appearance,
    fill: DrawnFill,
) -> Result<(), String> {
    let what = match fill {
        DrawnFill::Selection => "the selection",
        DrawnFill::FoundWord => "the found word",
    };
    let frame =
        frame.ok_or_else(|| format!("expected {what} drawn, but no frame has been drawn"))?;
    let drawn = fills_of(&drawn_items(frame), fill_colour(fill, appearance));
    if drawn.is_empty() {
        return Ok(());
    }
    let written: Vec<String> = drawn.into_iter().map(written_rect).collect();
    Err(format!(
        "expected {what} drawn none, but the last frame drew {}",
        written.join(", ")
    ))
}
