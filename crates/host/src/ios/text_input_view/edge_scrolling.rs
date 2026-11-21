use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};

use super::TextInputView;
use crate::apple::Utf16Range;
use crate::ios::handle_edge_scrolling::HandleEdgeScrolling;
use crate::ios::text_positions::TextPosition;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelectionEnd {
    Start,
    End,
}

/// The end of the selection the platform's handle drag moves, and where it is aimed at in the text input view.
#[derive(Clone, Copy, Debug)]
struct DraggedEnd {
    end: SelectionEnd,
    aimed_at: CGPoint,
}

/// What the text input view keeps to scroll while a selection handle is held at an edge of the scroll view.
#[derive(Default)]
pub struct HandleDrag {
    scrolling: RefCell<HandleEdgeScrolling>,
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
    dragged_end: Cell<Option<DraggedEnd>>,
}

impl TextInputView {
    /// Notes which end of the selection the platform moves to `range`, and where that end now is, so that scrolling
    /// at an edge carries it on.
    pub(super) fn note_dragged_end(&self, range: Utf16Range) {
        let Some(before) = self.with_document(|document| document.selected_range()) else {
            return;
        };
        let end = if range.start == range.end
            || (range.start == before.start && range.end != before.end)
        {
            Some(SelectionEnd::End)
        } else if range.end == before.end && range.start != before.start {
            Some(SelectionEnd::Start)
        } else {
            self.ivars()
                .handle_drag
                .dragged_end
                .get()
                .map(|dragged| dragged.end)
        };
        let dragged = end.map(|end| {
            let units = match end {
                SelectionEnd::Start => range.start,
                SelectionEnd::End => range.end,
            };
            let caret = self.caret_rect(&TextPosition::at(self.mtm(), units));
            DraggedEnd {
                end,
                aimed_at: CGPoint::new(caret.origin.x, caret.origin.y + caret.size.height / 2.0),
            }
        });
        self.ivars().handle_drag.dragged_end.set(dragged);
    }

    /// Starts or stops scrolling at an edge as the finger that drags the selection moves, lifts or comes to an edge.
    pub fn follow_handle_drag(&self) {
        let drag = &self.ivars().handle_drag;
        let finger = self
            .ivars()
            .tap_watch
            .get()
            .and_then(|watch| watch.finger_dragging_selection());
        let scroll_view = self.ivars().scroll_view.load();
        match (finger, scroll_view) {
            (Some(finger), Some(scroll_view)) if !scroll_view.isDragging() => {
                let in_content = scroll_view.convertPoint_fromView(finger, None);
                let finger_y = in_content.y - scroll_view.contentOffset().y;
                let height = scroll_view.bounds().size.height;
                drag.scrolling
                    .borrow_mut()
                    .finger_at(finger_y, height, CACurrentMediaTime());
            }
            _ => drag.scrolling.borrow_mut().finger_lifted(),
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
        let distance = drag.scrolling.borrow_mut().advance(at_s);
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        let offset = scroll_view.contentOffset();
        let furthest =
            (scroll_view.contentSize().height - scroll_view.bounds().size.height).max(0.0);
        let scrolled_to = (offset.y + distance).clamp(0.0, furthest);
        if (scrolled_to - offset.y).abs() < f64::EPSILON {
            return;
        }
        scroll_view.setContentOffset_animated(CGPoint::new(offset.x, scrolled_to), false);
        if let Some(dragged) = drag.dragged_end.get() {
            let aimed_at = CGPoint::new(
                dragged.aimed_at.x,
                dragged.aimed_at.y + scrolled_to - offset.y,
            );
            self.move_dragged_end(dragged.end, aimed_at);
        }
    }

    fn move_dragged_end(&self, end: SelectionEnd, aimed_at: CGPoint) {
        let drag = &self.ivars().handle_drag;
        let Some(units) = self
            .closest(aimed_at, None)
            .and_then(|position| TextPosition::units_of(&position))
        else {
            return;
        };
        let Some(before) = self.with_document(|document| document.selected_range()) else {
            return;
        };
        let kept = match end {
            SelectionEnd::Start => before.end,
            SelectionEnd::End => before.start,
        };
        let range = Utf16Range {
            start: units.min(kept),
            end: units.max(kept),
        };
        let end = if units < kept {
            SelectionEnd::Start
        } else {
            SelectionEnd::End
        };
        drag.dragged_end.set(Some(DraggedEnd { end, aimed_at }));
        if range != before && range.start != range.end {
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
