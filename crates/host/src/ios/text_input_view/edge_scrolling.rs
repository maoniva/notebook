use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use super::TextInputView;
use super::tap_watch::FingerPlaces;
use crate::apple::Utf16Range;
use crate::ios::handle_edge_scrolling::HandleEdgeScrolling;
use crate::ios::text_positions::TextPosition;

/// The selection the host moves itself once it scrolls under a handle drag: UIKit stops following the finger then.
#[derive(Clone, Copy, Debug)]
struct TakenOverDrag {
    kept_end: usize,
    is_caret: bool,
    from_finger_to_dragged_end: CGPoint,
}

/// What the text input view keeps to scroll while a selection handle is held at an edge of the scroll view.
#[derive(Default)]
pub struct HandleDrag {
    scrolling: RefCell<HandleEdgeScrolling>,
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
    taken_over: Cell<Option<TakenOverDrag>>,
}

impl TextInputView {
    /// Starts or stops scrolling at an edge as the finger that drags the selection moves, lifts or comes to an edge,
    /// and moves the selection with the finger once the host has taken the drag over.
    pub fn follow_handle_drag(&self) {
        let drag = &self.ivars().handle_drag;
        let finger = self
            .ivars()
            .tap_watch
            .get()
            .and_then(|watch| watch.finger_in_text_gesture());
        let scroll_view = self.ivars().scroll_view.load();
        match (finger, scroll_view) {
            (Some(finger), Some(scroll_view)) if !scroll_view.isDragging() => {
                let in_content = scroll_view.convertPoint_fromView(finger.now, None);
                let finger_y = in_content.y - scroll_view.contentOffset().y;
                let height = scroll_view.bounds().size.height;
                drag.scrolling
                    .borrow_mut()
                    .finger_at(finger_y, height, CACurrentMediaTime());
                self.move_taken_over_selection(finger.now);
            }
            _ => {
                drag.scrolling.borrow_mut().finger_lifted();
                drag.taken_over.set(None);
            }
        }
        if drag.scrolling.borrow().is_scrolling() {
            self.start_edge_refreshes();
        } else {
            self.stop_edge_refreshes();
        }
    }

    /// Scrolls the scroll view on to `at_s`, the time of the refresh, and moves the dragged end of the selection to
    /// the text that came under the finger.
    pub(super) fn scroll_at_edge(&self, at_s: f64) {
        let drag = &self.ivars().handle_drag;
        let finger = self
            .ivars()
            .tap_watch
            .get()
            .and_then(|watch| watch.finger_in_text_gesture());
        let (Some(finger), Some(scroll_view)) = (finger, self.ivars().scroll_view.load()) else {
            return;
        };
        let distance = drag.scrolling.borrow_mut().advance(at_s);
        let offset = scroll_view.contentOffset();
        let furthest =
            (scroll_view.contentSize().height - scroll_view.bounds().size.height).max(0.0);
        let scrolled_to = (offset.y + distance).clamp(0.0, furthest);
        if (scrolled_to - offset.y).abs() < f64::EPSILON {
            return;
        }
        if drag.taken_over.get().is_none() {
            drag.taken_over.set(self.take_drag_over(finger));
        }
        scroll_view.setContentOffset_animated(CGPoint::new(offset.x, scrolled_to), false);
        self.move_taken_over_selection(finger.now);
    }

    fn take_drag_over(&self, finger: FingerPlaces) -> Option<TakenOverDrag> {
        let selected = self.with_document(|document| document.selected_range())?;
        let down = self.convertPoint_fromView(finger.down, None);
        let start = caret_middle(self.caret_rect(&TextPosition::at(self.mtm(), selected.start)));
        let end = caret_middle(self.caret_rect(&TextPosition::at(self.mtm(), selected.end)));
        let end_is_dragged = squared_distance(down, end) <= squared_distance(down, start);
        let (kept_end, dragged) = if end_is_dragged {
            (selected.start, end)
        } else {
            (selected.end, start)
        };
        Some(TakenOverDrag {
            kept_end,
            is_caret: selected.start == selected.end,
            from_finger_to_dragged_end: CGPoint::new(dragged.x - down.x, dragged.y - down.y),
        })
    }

    fn move_taken_over_selection(&self, finger_in_window: CGPoint) {
        let Some(taken_over) = self.ivars().handle_drag.taken_over.get() else {
            return;
        };
        let finger = self.convertPoint_fromView(finger_in_window, None);
        let aimed_at = CGPoint::new(
            finger.x + taken_over.from_finger_to_dragged_end.x,
            finger.y + taken_over.from_finger_to_dragged_end.y,
        );
        let Some(units) = self
            .closest(aimed_at, None)
            .and_then(|position| TextPosition::units_of(&position))
        else {
            return;
        };
        let range = if taken_over.is_caret {
            Utf16Range {
                start: units,
                end: units,
            }
        } else if units == taken_over.kept_end {
            return;
        } else {
            Utf16Range {
                start: units.min(taken_over.kept_end),
                end: units.max(taken_over.kept_end),
            }
        };
        if self.with_document(|document| document.selected_range()) != Some(range) {
            self.select_and_tell(range);
        }
    }

    fn start_edge_refreshes(&self) {
        let drag = &self.ivars().handle_drag;
        if drag.display_link.borrow().is_some() {
            return;
        }
        let target: &AnyObject = self.as_ref();
        // SAFETY: the display link calls `scrollAtHandleEdge:` on the text input view, which defines it taking the
        // display link as its one argument; the link holds the view strongly until `stop_edge_refreshes` invalidates
        // it.
        let display_link = unsafe {
            CADisplayLink::displayLinkWithTarget_selector(target, sel!(scrollAtHandleEdge:))
        };
        // SAFETY: `NSRunLoopCommonModes` is a constant string that Foundation defines and never frees, and the link
        // is added to the main run loop, on whose thread it then calls the view.
        unsafe {
            display_link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes);
        };
        drag.display_link.replace(Some(display_link));
    }

    fn stop_edge_refreshes(&self) {
        if let Some(display_link) = self.ivars().handle_drag.display_link.take() {
            display_link.invalidate();
        }
    }
}

fn caret_middle(caret: CGRect) -> CGPoint {
    CGPoint::new(
        caret.origin.x + caret.size.width / 2.0,
        caret.origin.y + caret.size.height / 2.0,
    )
}

fn squared_distance(from: CGPoint, to: CGPoint) -> f64 {
    let (across, down) = (to.x - from.x, to.y - from.y);
    across.mul_add(across, down * down)
}
