use geometry::{Point, Rect, Size};

const REACH_SIDEWAYS: f32 = 28.0;
const START_REACH_ABOVE_ITS_LINE: f32 = 13.0;
const END_REACH_BELOW_ITS_LINE: f32 = 31.0;

/// Where a finger takes hold of the platform's selection handle at the start of a selection, whose knob stands above
/// its line, given the caret's rectangle there (`docs/research/ios-selection-handles.md`).
#[must_use]
pub fn start_handle_reach(caret: Rect) -> Rect {
    reach_around(caret, START_REACH_ABOVE_ITS_LINE, 0.0)
}

/// Where a finger takes hold of the platform's selection handle at the end of a selection, whose knob hangs below its
/// line, given the caret's rectangle there (`docs/research/ios-selection-handles.md`).
#[must_use]
pub fn end_handle_reach(caret: Rect) -> Rect {
    reach_around(caret, 0.0, END_REACH_BELOW_ITS_LINE)
}

fn reach_around(caret: Rect, above: f32, below: f32) -> Rect {
    Rect::new(
        Point::new(caret.origin.x - REACH_SIDEWAYS, caret.origin.y - above),
        Size::new(
            2.0_f32.mul_add(REACH_SIDEWAYS, caret.size.width),
            caret.size.height + above + below,
        ),
    )
}
