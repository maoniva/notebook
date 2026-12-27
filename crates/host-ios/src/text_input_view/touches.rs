use host_contract::{
    EventOutcome, HitKind, KeyState, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, msg_send};
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSSet;
use objc2_ui_kit::{
    UIEvent, UIGestureRecognizer, UIPanGestureRecognizer, UIPress, UIPressesEvent, UITouch, UIView,
};

use super::TextInputView;
use super::tap_watch::TapWatch;
use crate::caret_tap::CaretPlace;
use crate::frame_watcher::{FrameCause, tell_frame_watcher};
use crate::key_presses::key_event;
use host_apple::{KeyTaker, time_since_event};

impl TextInputView {
    pub(super) fn lets_gesture_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
        let view: &UIView = self.as_ref();
        let is_text_gesture = recognizer
            .view()
            .is_some_and(|recognizer_view| std::ptr::eq(&raw const *recognizer_view, view));
        let allowed = if is_text_gesture {
            self.kind_where_text_gesture_started(recognizer)
                .is_some_and(HitKind::lets_text_gestures_begin)
        } else {
            self.kind_where_gesture_started(recognizer) != Some(HitKind::Toolbar)
                && self.ivars().app_touches.borrow().is_empty()
        };
        // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on the superclass as
        // here, and is called with the arguments UIKit passed.
        allowed && unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
    }

    /// Whether `recognizer` is `notebook_pan`, the notebook scroll view's pan, starting where the app answers
    /// `HitKind::Toolbar`, which it must not begin: a finger's pan that starts on the toolbar, on its row's scroll view
    /// as on the rest of it, leaves the notebook where it is.
    pub fn toolbar_holds_notebook_pan(
        &self,
        notebook_pan: &UIPanGestureRecognizer,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let notebook_pan: &UIGestureRecognizer = notebook_pan;
        std::ptr::eq(notebook_pan, recognizer)
            && self.kind_where_gesture_started(recognizer) == Some(HitKind::Toolbar)
    }

    /// Whether `recognizer` is a pan that starts where the app answers `HitKind::KeepsPans`, such as on the header of a
    /// sheet over the scroll views, which no scroll view's pan may begin from.
    pub fn app_keeps_pan(
        &self,
        pan: &UIPanGestureRecognizer,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let pan: &UIGestureRecognizer = pan;
        std::ptr::eq(pan, recognizer)
            && self.kind_where_gesture_started(recognizer) == Some(HitKind::KeepsPans)
    }

    /// Whether `recognizer` is `notebook_pan`, the notebook scroll view's pan, whose finger the selection has: it
    /// touched down where the app answers `HitKind::SelectionHandle`, or drags the selection by a gesture of the
    /// platform's.
    pub fn selection_keeps_notebook_pan(
        &self,
        notebook_pan: &UIPanGestureRecognizer,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let notebook_pan: &UIGestureRecognizer = notebook_pan;
        std::ptr::eq(notebook_pan, recognizer)
            && (self.finger_drags_selection()
                || self.kind_where_gesture_started(recognizer) == Some(HitKind::SelectionHandle))
    }

    /// Whether `recognizer` is `notebook_pan`, the notebook scroll view's pan, starting outside the region the app gave
    /// the window's first scroller, as over a phone's notes sidebar, where an up-and-down pan belongs to the note list
    /// or to nothing.
    pub fn pan_starts_outside_notebook_region(
        &self,
        notebook_pan: &UIPanGestureRecognizer,
        recognizer: &UIGestureRecognizer,
    ) -> bool {
        let notebook_pan: &UIGestureRecognizer = notebook_pan;
        let view: &UIView = self.as_ref();
        let Some(point) = self.app_point_of(where_gesture_started(recognizer, view)) else {
            return false;
        };
        std::ptr::eq(notebook_pan, recognizer)
            && self
                .ivars()
                .scroll_view
                .load()
                .and_then(|scroll_view| {
                    scroll_view.with_host(|host, _| {
                        host.scrollers()
                            .first()
                            .is_some_and(|first| !first.region.contains(point))
                    })
                })
                .unwrap_or(false)
    }

    fn kind_where_text_gesture_started(&self, recognizer: &UIGestureRecognizer) -> Option<HitKind> {
        let finger_down = self
            .ivars()
            .tap_watch
            .get()
            .and_then(|watch| watch.finger_down_in_window());
        let Some(finger_down) = finger_down else {
            return self.kind_where_gesture_started(recognizer);
        };
        self.app_point_of(self.convertPoint_fromView(finger_down, None))
            .and_then(|point| self.hit_kind_at(point))
    }

    fn kind_where_gesture_started(&self, recognizer: &UIGestureRecognizer) -> Option<HitKind> {
        let view: &UIView = self.as_ref();
        self.app_point_of(where_gesture_started(recognizer, view))
            .and_then(|point| self.hit_kind_at(point))
    }

    /// Whether a finger the app took holds the toolbar, so that the finger resting there is not the person dragging
    /// the scroll view.
    pub fn holds_toolbar_touch(&self) -> bool {
        !self.ivars().toolbar_touches.borrow().is_empty()
    }

    /// Passes the app the touches that start on a control, on the toolbar or where the app keeps pans from scrollers
    /// (`HitKind::KeepsPans`), and the rest on to the platform. A touch on the text, a selection handle or the paper, or
    /// one on a control or where the app keeps pans that the app did not take, goes to the platform and is watched by
    /// the app as well, which may take it for a pan of its own as it moves, such as the phone's strip of sidebars, but
    /// not from a selection handle. A touch on the toolbar that the app did not take goes to the platform alone, and the
    /// app is told it was cancelled.
    pub fn touches_down(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
        tell_watcher_of_touch(event);
        let mut passed_on = Vec::new();
        for touch in touches {
            let place = self.app_point_of(touch.locationInView(Some(self.as_ref())));
            let kind = place.and_then(|point| self.hit_kind_at(point));
            let on_control = matches!(
                kind,
                Some(HitKind::Control | HitKind::Toolbar | HitKind::KeepsPans)
            );
            if on_control && self.send_touch(&touch, PointerPhase::Down) == EventOutcome::Handled {
                self.ivars().app_touches.borrow_mut().push(touch_id(&touch));
                if kind == Some(HitKind::Toolbar) {
                    self.ivars()
                        .toolbar_touches
                        .borrow_mut()
                        .push(touch_id(&touch));
                }
            } else {
                if kind.is_some_and(|kind| {
                    kind == HitKind::Background || kind.lets_text_gestures_begin()
                }) {
                    self.send_touch(&touch, PointerPhase::Down);
                }
                if kind == Some(HitKind::Toolbar) {
                    self.send_touch(&touch, PointerPhase::Cancel);
                } else if kind.is_some() {
                    self.ivars()
                        .watched_touches
                        .borrow_mut()
                        .push(touch_id(&touch));
                }
                passed_on.push(touch);
            }
        }
        if !passed_on.is_empty() {
            let rest = NSSet::from_retained_slice(&passed_on);
            // SAFETY: `touchesBegan:withEvent:` takes a set of touches and an optional event and returns nothing, on
            // the superclass as here, and is called with the touches the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), touchesBegan: &*rest, withEvent: event] };
        }
    }

    /// Passes the app the moves of the touches it took, and the rest on to the platform. A watched touch whose move the
    /// app takes, as the start of its own pan, becomes the app's: the platform is told it was cancelled, and its gestures
    /// over the text let go of it. Its tap recognizer would otherwise take a touch that goes some 40 points for a tap,
    /// and cancel it as the finger lifts, so the app would hear of no lift. The app hears first of a drag of the
    /// selection the platform began with the same move.
    pub fn touches_moved_on(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>) {
        tell_watcher_of_touch(event);
        if let Some(watch) = self.ivars().tap_watch.get() {
            watch.see_finger(touches);
        }
        let rest = self.send_app_touches(touches, PointerPhase::Move, false);
        let rest = self.take_watched_touches_the_app_wants(rest, event);
        if !rest.is_empty() {
            let rest = NSSet::from_retained_slice(&rest);
            // SAFETY: `touchesMoved:withEvent:` takes a set of touches and an optional event and returns nothing, on
            // the superclass as here, and is called with the touches the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), touchesMoved: &*rest, withEvent: event] };
        }
    }

    /// Passes the app the ends of the touches it took, or their cancelling, and the rest on to the platform.
    pub fn touches_up(&self, touches: &NSSet<UITouch>, event: Option<&UIEvent>, cancelled: bool) {
        let phase = if cancelled {
            PointerPhase::Cancel
        } else {
            PointerPhase::Up
        };
        tell_watcher_of_touch(event);
        self.send_watched_touch_ends(touches, phase);
        let rest = self.send_app_touches(touches, phase, true);
        if rest.is_empty() {
            return;
        }
        let rest = NSSet::from_retained_slice(&rest);
        if cancelled {
            // SAFETY: `touchesCancelled:withEvent:` takes a set of touches and an optional event and returns nothing,
            // on the superclass as here, and is called with the touches the app did not take and the event UIKit
            // passed.
            let () = unsafe { msg_send![super(self), touchesCancelled: &*rest, withEvent: event] };
        } else {
            // SAFETY: `touchesEnded:withEvent:` takes a set of touches and an optional event and returns nothing, on
            // the superclass as here, and is called with the touches the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), touchesEnded: &*rest, withEvent: event] };
        }
    }

    pub(super) fn presses_down(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
        let composing = self
            .with_document(|document| document.marked_range().is_some())
            .unwrap_or(false);
        let mut passed_on = Vec::new();
        for press in presses {
            let Some(key) = press.key(self.mtm()) else {
                passed_on.push(press);
                continue;
            };
            let (key_event, taker) = key_event(&key, KeyState::Pressed, composing);
            let handled = taker == KeyTaker::App
                && self.ivars().scroll_view.load().and_then(|scroll_view| {
                    scroll_view.with_host(|host, now| host.send_key(key_event, now))
                }) == Some(EventOutcome::Handled);
            if let Some(scroll_view) = self.ivars().scroll_view.load() {
                if handled {
                    scroll_view.note_typing();
                }
                scroll_view.note_happening(
                    "key pressed",
                    &format!("code={} taken_by_app={handled}", key.keyCode().0),
                );
            }
            if handled {
                self.ivars().app_keys.borrow_mut().push(key.keyCode().0);
            } else {
                passed_on.push(press);
            }
        }
        if !passed_on.is_empty() {
            let rest = NSSet::from_retained_slice(&passed_on);
            // SAFETY: `pressesBegan:withEvent:` takes a set of presses and an optional event and returns nothing, on
            // the superclass as here, and is called with the presses the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), pressesBegan: &*rest, withEvent: event] };
        }
    }

    pub(super) fn presses_up(
        &self,
        presses: &NSSet<UIPress>,
        event: Option<&UIPressesEvent>,
        cancelled: bool,
    ) {
        let mut passed_on = Vec::new();
        for press in presses {
            let taken = press.key(self.mtm()).filter(|key| {
                let mut app_keys = self.ivars().app_keys.borrow_mut();
                let place = app_keys.iter().position(|code| *code == key.keyCode().0);
                place.map(|place| app_keys.remove(place)).is_some()
            });
            match taken {
                Some(key) => {
                    let (key_event, _) = key_event(&key, KeyState::Released, false);
                    if let Some(scroll_view) = self.ivars().scroll_view.load() {
                        scroll_view.with_host(|host, now| host.send_key(key_event, now));
                    }
                }
                None => passed_on.push(press),
            }
        }
        if passed_on.is_empty() {
            return;
        }
        let rest = NSSet::from_retained_slice(&passed_on);
        if cancelled {
            // SAFETY: `pressesCancelled:withEvent:` takes a set of presses and an optional event and returns nothing,
            // on the superclass as here, and is called with the presses the app did not take and the event UIKit
            // passed.
            let () = unsafe { msg_send![super(self), pressesCancelled: &*rest, withEvent: event] };
        } else {
            // SAFETY: `pressesEnded:withEvent:` takes a set of presses and an optional event and returns nothing, on
            // the superclass as here, and is called with the presses the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), pressesEnded: &*rest, withEvent: event] };
        }
    }

    /// How far across the window `across` is, its middle with none, and what lies under each point down it there, as
    /// runs of one kind from top to bottom in the window's points, for a scenario to aim a drag at blank paper or to
    /// see whether a menu is open.
    pub fn hit_kinds_down_a_line(&self, across: Option<f64>) -> (f64, Vec<(HitKind, f64, f64)>) {
        let Some(window) = self.window() else {
            return (0.0, Vec::new());
        };
        let size = window.bounds().size;
        let across = across.unwrap_or(size.width / 2.0);
        let mut runs: Vec<(HitKind, f64, f64)> = Vec::new();
        let rows = (0..u32::MAX)
            .map(f64::from)
            .take_while(|y| *y < size.height);
        for y in rows {
            let place = self.convertPoint_fromView(CGPoint::new(across, y), None);
            let kind = self
                .app_point_of(place)
                .and_then(|point| self.hit_kind_at(point));
            match (runs.last_mut(), kind) {
                (_, None) => {}
                (Some((last, _, bottom)), Some(kind)) if *last == kind => *bottom = y,
                (_, Some(kind)) => runs.push((kind, y, y)),
            }
        }
        (across, runs)
    }

    fn hit_kind_at(&self, point: geometry::Point) -> Option<HitKind> {
        let scroll_view = self.ivars().scroll_view.load()?;
        scroll_view.with_host(|host, _| host.hit_kind(point))
    }

    fn take_watched_touches_the_app_wants(
        &self,
        touches: Vec<Retained<UITouch>>,
        event: Option<&UIEvent>,
    ) -> Vec<Retained<UITouch>> {
        let mut rest = Vec::new();
        let mut taken = Vec::new();
        for touch in touches {
            let id = touch_id(&touch);
            let watched = self.ivars().watched_touches.borrow().contains(&id);
            if watched && self.send_touch(&touch, PointerPhase::Move) == EventOutcome::Handled {
                self.ivars()
                    .watched_touches
                    .borrow_mut()
                    .retain(|kept| *kept != id);
                self.ivars().app_touches.borrow_mut().push(id);
                self.end_text_gestures_of(&touch);
                taken.push(touch);
            } else {
                rest.push(touch);
            }
        }
        if !taken.is_empty() {
            let taken = NSSet::from_retained_slice(&taken);
            // SAFETY: `touchesCancelled:withEvent:` takes a set of touches and an optional event and returns nothing,
            // on the superclass as here, and is called with touches the superclass was given as they began and the
            // event UIKit passed.
            let () = unsafe { msg_send![super(self), touchesCancelled: &*taken, withEvent: event] };
        }
        rest
    }

    fn end_text_gestures_of(&self, touch: &UITouch) {
        let view: &UIView = self.as_ref();
        let recognizers = touch.gestureRecognizers();
        for recognizer in recognizers.iter().flat_map(|all| all.iter()) {
            let on_the_text = recognizer
                .view()
                .is_some_and(|recognizer_view| std::ptr::eq(&raw const *recognizer_view, view));
            let object: &AnyObject = recognizer.as_ref();
            let only_watches = object.downcast_ref::<TapWatch>().is_some();
            if on_the_text && !only_watches && recognizer.isEnabled() {
                recognizer.setEnabled(false);
                recognizer.setEnabled(true);
            }
        }
    }

    fn send_watched_touch_ends(&self, touches: &NSSet<UITouch>, phase: PointerPhase) {
        for touch in touches {
            let id = touch_id(&touch);
            let mut watched_touches = self.ivars().watched_touches.borrow_mut();
            let Some(place) = watched_touches.iter().position(|kept| *kept == id) else {
                continue;
            };
            watched_touches.remove(place);
            drop(watched_touches);
            self.send_touch(&touch, phase);
        }
    }

    fn send_app_touches(
        &self,
        touches: &NSSet<UITouch>,
        phase: PointerPhase,
        ending: bool,
    ) -> Vec<Retained<UITouch>> {
        let mut rest = Vec::new();
        for touch in touches {
            let id = touch_id(&touch);
            let taken = self.ivars().app_touches.borrow().contains(&id);
            if taken {
                self.send_touch(&touch, phase);
                if ending {
                    self.ivars()
                        .app_touches
                        .borrow_mut()
                        .retain(|kept| *kept != id);
                    self.ivars()
                        .toolbar_touches
                        .borrow_mut()
                        .retain(|kept| *kept != id);
                }
            } else {
                rest.push(touch);
            }
        }
        rest
    }

    fn send_touch(&self, touch: &UITouch, phase: PointerPhase) -> EventOutcome {
        let Some(position) = self.app_point_of(touch.locationInView(Some(self.as_ref()))) else {
            return EventOutcome::Ignored;
        };
        let button = matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary);
        let pointer = PointerEvent {
            pointer: PointerId(u64::try_from(touch_id(touch)).unwrap_or(u64::MAX)),
            kind: PointerKind::Finger,
            phase,
            position,
            button,
            modifiers: Modifiers::NONE,
            told_late_by: time_since_event(touch.timestamp()),
        };
        self.ivars()
            .scroll_view
            .load()
            .and_then(|scroll_view| {
                scroll_view.with_host(|host, now| host.send_pointer(pointer, now))
            })
            .unwrap_or(EventOutcome::Ignored)
    }
}

fn where_gesture_started(recognizer: &UIGestureRecognizer, view: &UIView) -> CGPoint {
    let place_now = recognizer.locationInView(Some(view));
    let object: &AnyObject = recognizer.as_ref();
    object
        .downcast_ref::<UIPanGestureRecognizer>()
        .map_or(place_now, |pan| {
            let moved_by = pan.translationInView(Some(view));
            CGPoint::new(place_now.x - moved_by.x, place_now.y - moved_by.y)
        })
}

fn tell_watcher_of_touch(event: Option<&UIEvent>) {
    tell_frame_watcher(|watcher| {
        watcher.frame_asked(FrameCause::Touch);
        if let Some(event) = event {
            watcher.touch_arrived(event.timestamp());
        }
    });
}

fn touch_id(touch: &UITouch) -> usize {
    std::ptr::from_ref(touch).addr()
}

impl TextInputView {
    /// Where the caret stands on the screen, for a finger at `finger_in_window` that may tap it: `None` unless the
    /// finger is on the text and the selection is a caret that is drawn, as it is while the view takes text input.
    pub fn caret_for_tap_at(&self, finger_in_window: CGPoint) -> Option<CaretPlace> {
        if !self.isFirstResponder() {
            return None;
        }
        let in_view = self.convertPoint_fromView(finger_in_window, None);
        let kind = self
            .app_point_of(in_view)
            .and_then(|point| self.hit_kind_at(point));
        if kind != Some(HitKind::Text) {
            return None;
        }
        let selected = self.with_document(|document| document.selected_range())?;
        if selected.start != selected.end {
            return None;
        }
        let caret = self.caret_rect_on_screen(selected.start);
        Some(CaretPlace {
            x: caret.origin.x + caret.size.width / 2.0,
            top: caret.origin.y,
            bottom: caret.origin.y + caret.size.height,
        })
    }
}
