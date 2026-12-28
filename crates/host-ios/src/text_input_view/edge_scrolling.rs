use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_quartz_core::{CACurrentMediaTime, CADisplayLink};
use objc2_ui_kit::UIScrollView;

use super::TextInputView;
use super::tap_watch::FingerPlaces;
use crate::edge_scrolling::{EdgeScrolling, FLOATING_CARET_EDGE_RULES, HANDLE_EDGE_RULES};
use crate::refresh_rate::moving_display_link;
use crate::text_input_place::TextInputPlace;
use crate::text_positions::TextPosition;
use host_apple::Utf16Range;

#[derive(Clone, Copy, Debug)]
struct SelectionDragTakenOver {
    kept_end: usize,
    is_caret: bool,
    from_finger_to_dragged_end: CGPoint,
}

/// What the text input view keeps to scroll while a selection handle, or the floating caret, is held at an edge of the
/// scroll view.
pub struct HandleDrag {
    scrolling: RefCell<EdgeScrolling>,
    floating_caret_scrolling: RefCell<EdgeScrolling>,
    display_link: RefCell<Option<Retained<CADisplayLink>>>,
    taken_over: Cell<Option<SelectionDragTakenOver>>,
    app_told_of_drag: Cell<bool>,
}

impl Default for HandleDrag {
    fn default() -> Self {
        Self {
            scrolling: RefCell::new(EdgeScrolling::new(HANDLE_EDGE_RULES)),
            floating_caret_scrolling: RefCell::new(EdgeScrolling::new(FLOATING_CARET_EDGE_RULES)),
            display_link: RefCell::default(),
            taken_over: Cell::default(),
            app_told_of_drag: Cell::default(),
        }
    }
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
        let floating_caret = self.floating_caret_middle_in_window();
        self.tell_app_of_selection_drag(finger.is_some());
        let seen = scroll_view
            .as_ref()
            .filter(|_| self.place() == TextInputPlace::AppArea)
            .filter(|scroll_view| !scroll_view.isDragging())
            .filter(|scroll_view| {
                scroll_view
                    .with_host(|host, _| scroll_view.scrolls_the_text_input(host))
                    .unwrap_or(false)
            })
            .map(|scroll_view| {
                let from_top = |in_window: CGPoint| {
                    scroll_view.convertPoint_fromView(in_window, None).y
                        - scroll_view.contentOffset().y
                };
                (scroll_view.seen_span(), from_top)
            });
        let now = CACurrentMediaTime();
        match (finger, floating_caret, seen) {
            (Some(finger), _, Some((seen, from_top))) => {
                drag.scrolling
                    .borrow_mut()
                    .finger_at(from_top(finger.now), seen, now);
                drag.floating_caret_scrolling.borrow_mut().finger_lifted();
                self.move_taken_over_selection(finger.now);
            }
            (None, Some(floating_caret), Some((seen, from_top))) => {
                drag.floating_caret_scrolling.borrow_mut().finger_at(
                    from_top(floating_caret),
                    seen,
                    now,
                );
                drag.scrolling.borrow_mut().finger_lifted();
                drag.taken_over.set(None);
            }
            _ => {
                drag.scrolling.borrow_mut().finger_lifted();
                drag.floating_caret_scrolling.borrow_mut().finger_lifted();
                drag.taken_over.set(None);
            }
        }
        if drag.scrolling.borrow().is_scrolling()
            || drag.floating_caret_scrolling.borrow().is_scrolling()
        {
            self.start_edge_refreshes();
        } else {
            self.stop_edge_refreshes();
        }
    }

    /// Whether a finger drags the selection by a gesture of the platform's, such as a selection handle or the loupe.
    pub fn finger_drags_selection(&self) -> bool {
        self.ivars()
            .tap_watch
            .get()
            .is_some_and(|watch| watch.finger_in_text_gesture().is_some())
    }

    fn tell_app_of_selection_drag(&self, dragging: bool) {
        let told = &self.ivars().handle_drag.app_told_of_drag;
        if told.get() == dragging {
            return;
        }
        if let Some(scroll_view) = self.ivars().scroll_view.load() {
            scroll_view.note_happening("selection drag", &format!("dragging={dragging}"));
            let delivered = scroll_view
                .with_host(|host, now| host.send_platform_selection_drag(dragging, now))
                .is_some();
            told.set(dragging && delivered);
            if dragging {
                scroll_view.let_go_of_finger();
            }
        }
    }

    pub(super) fn scroll_at_edge(&self, at_s: f64) {
        let drag = &self.ivars().handle_drag;
        let finger = self
            .ivars()
            .tap_watch
            .get()
            .and_then(|watch| watch.finger_in_text_gesture());
        let Some(scroll_view) = self.ivars().scroll_view.load() else {
            return;
        };
        if finger.is_none() && self.ivars().floating.is_floating() {
            let distance = drag.floating_caret_scrolling.borrow_mut().advance(at_s);
            let scrolled = scroll_by(&scroll_view, distance);
            self.follow_scroll_with_floating_caret(scrolled);
            return;
        }
        let Some(finger) = finger else {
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

    fn take_drag_over(&self, finger: FingerPlaces) -> Option<SelectionDragTakenOver> {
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
        Some(SelectionDragTakenOver {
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
        let display_link = unsafe { moving_display_link(target, sel!(scrollAtHandleEdge:)) };
        drag.display_link.replace(Some(display_link));
    }

    fn stop_edge_refreshes(&self) {
        if let Some(display_link) = self.ivars().handle_drag.display_link.take() {
            display_link.invalidate();
        }
    }
}

fn scroll_by(scroll_view: &UIScrollView, distance: f64) -> f64 {
    let offset = scroll_view.contentOffset();
    let furthest = (scroll_view.contentSize().height - scroll_view.bounds().size.height).max(0.0);
    let scrolled_to = (offset.y + distance).clamp(0.0, furthest);
    if (scrolled_to - offset.y).abs() >= f64::EPSILON {
        scroll_view.setContentOffset_animated(CGPoint::new(offset.x, scrolled_to), false);
    }
    scrolled_to - offset.y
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
