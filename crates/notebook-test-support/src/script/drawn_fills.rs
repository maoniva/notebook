use drawing::Colour;
use geometry::Rect;
use host_contract::{Appearance, Frame};

use crate::drawn_items::{DrawnItem, DrawnShape, drawn_items};
use crate::script::drawn_in_steps::{theme_colour, written_rect};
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

/// Checks that `frame` fills nothing in the colour of `fill`, inside clips, fades and scalings too.
pub fn check_no_fill_drawn(
    frame: Option<&Frame>,
    appearance: Appearance,
    fill: DrawnFill,
) -> Result<(), String> {
    let (what, colour_name) = match fill {
        DrawnFill::Selection => ("the selection", "selection"),
        DrawnFill::FoundWord => ("the found word", "found word"),
    };
    let frame =
        frame.ok_or_else(|| format!("expected {what} drawn, but no frame has been drawn"))?;
    let colour = theme_colour(colour_name, appearance)
        .ok_or_else(|| format!("no theme names a colour \"{colour_name}\""))?;
    let drawn = fills_of(&drawn_items(frame), colour);
    if drawn.is_empty() {
        return Ok(());
    }
    let written: Vec<String> = drawn.into_iter().map(written_rect).collect();
    Err(format!(
        "expected {what} drawn none, but the last frame drew {}",
        written.join(", ")
    ))
}
