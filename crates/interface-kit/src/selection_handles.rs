use geometry::{Point, Rect, Size};

const HOLD_SIDEWAYS: f32 = 28.0;
const START_HOLD_ABOVE_ITS_LINE: f32 = 13.0;
const END_HOLD_BELOW_ITS_LINE: f32 = 31.0;

/// Whether a finger at `point` takes hold of one of the platform's selection handles, given the caret's rectangle at
/// the start and at the end of a selection that is no caret, where each has one.
///
/// The knob of the start's stands above its line and the knob of the end's hangs below its
/// (`docs/research/ios-selection-handles.md`).
#[must_use]
pub fn selection_handle_lies_at(
    point: Point,
    start_caret: Option<Rect>,
    end_caret: Option<Rect>,
) -> bool {
    let start = start_caret.map(|caret| hold_around(caret, START_HOLD_ABOVE_ITS_LINE, 0.0));
    let end = end_caret.map(|caret| hold_around(caret, 0.0, END_HOLD_BELOW_ITS_LINE));
    [start, end]
        .into_iter()
        .flatten()
        .any(|hold| hold.contains(point))
}

fn hold_around(caret: Rect, above: f32, below: f32) -> Rect {
    Rect::new(
        Point::new(caret.origin.x - HOLD_SIDEWAYS, caret.origin.y - above),
        Size::new(
            2.0_f32.mul_add(HOLD_SIDEWAYS, caret.size.width),
            caret.size.height + above + below,
        ),
    )
}
