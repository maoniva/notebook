use super::scroll_trace::ScrollTraceEntry;

const MILLISECONDS_IN_A_SECOND: f64 = 1000.0;

/// How far apart the app's and the native view's scrolling during a hold of a selection drag may be, as a share of
/// the native view's: `NSTextView` moves a step a tenth of a second, so a hold of a second and a half may end a step
/// either side of a smooth scroll at the same speed.
pub const SAME_SELECTION_DRAG_WITHIN: f64 = 0.1;

/// A selection dragged to one place past the end of the scroll view and held there, from that drag until the next
/// one, or until the trace's last entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionDragHold {
    /// How far past the bottom of the scroll view the pointer was, in points, or above its top when negative.
    pub past_the_end: f64,
    /// How long the pointer was held there.
    pub seconds: f64,
    /// How far the scroll view moved meanwhile, in points, towards the pointer.
    pub moved: f64,
}

/// The holds of the selection drags in `entries`, which are in the order of their times.
pub fn selection_drag_holds(entries: &[ScrollTraceEntry]) -> Vec<SelectionDragHold> {
    let mut holds = Vec::new();
    let mut scroller_offset = 0.0;
    let mut holding: Option<(f64, f64, f64)> = None;
    let mut ends = |holding: Option<(f64, f64, f64)>, at_ms: f64, offset: f64| {
        if let Some((past_the_end, from_ms, from_offset)) = holding {
            let towards_the_pointer = if past_the_end < 0.0 { -1.0 } else { 1.0 };
            holds.push(SelectionDragHold {
                past_the_end,
                seconds: (at_ms - from_ms) / MILLISECONDS_IN_A_SECOND,
                moved: (offset - from_offset) * towards_the_pointer,
            });
        }
    };
    for entry in entries {
        match *entry {
            ScrollTraceEntry::SelectionDragged {
                at_ms,
                past_the_end,
            } => {
                ends(holding, at_ms, scroller_offset);
                holding = Some((past_the_end, at_ms, scroller_offset));
            }
            ScrollTraceEntry::ScrollerMoved {
                scroller_offset: moved_to,
                ..
            } => scroller_offset = moved_to,
            _ => {}
        }
    }
    let last_ms = entries.last().map_or(0.0, ScrollTraceEntry::at_ms);
    ends(holding, last_ms, scroller_offset);
    holds
}

/// Adds to `differences` each hold in which the app scrolled further from the native view's distance than
/// [`SAME_SELECTION_DRAG_WITHIN`] of it, or a difference in how many holds there were.
pub fn differ_in_selection_drags(
    app: &[SelectionDragHold],
    native: &[SelectionDragHold],
    differences: &mut Vec<String>,
) {
    if app.len() != native.len() {
        differences.push(format!(
            "the app held a selection drag {} times and the native view {}",
            app.len(),
            native.len()
        ));
        return;
    }
    for (app, native) in app.iter().zip(native) {
        if (app.moved - native.moved).abs() > SAME_SELECTION_DRAG_WITHIN * native.moved.abs() {
            differences.push(format!(
                "with a selection dragged {:.1} points past the end, the app scrolled {:.1} points in {:.2} s and the \
                 native view {:.1}",
                app.past_the_end, app.moved, app.seconds, native.moved
            ));
        }
    }
}
