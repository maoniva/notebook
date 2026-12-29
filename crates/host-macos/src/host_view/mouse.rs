use host_apple::time_since_event;
use host_contract::{PointerButton, PointerPhase};
use objc2::{DefinedClass, Message};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSWindowStyleMask};

use super::HostContentView;
use crate::host_input;
use crate::key_presses::modifiers_of_flags;
use crate::text_input_client::app_point_from_window;
use crate::window_moving::{DragGoes, PressGoes, PressPlace, ReleaseGoes};

impl HostContentView {
    /// Whether the press that activates the window may move it too. `AppKit` sends an inactive window's press on only
    /// where its view says so; anywhere else, text included, it only activates the window.
    pub fn takes_first_mouse(&self, event: &NSEvent) -> bool {
        let takes = self.press_place(event, true).may_move_window();
        self.ivars().following.borrow_mut().activating_press = takes.then(|| event.eventNumber());
        takes
    }

    fn press_place(&self, event: &NSEvent, activates_window: bool) -> PressPlace {
        let position = app_point_from_window(self, event.locationInWindow());
        PressPlace {
            position,
            on_bare_paper: self
                .with_host(|host, _| host.is_bare_paper(position))
                .unwrap_or(false),
            in_full_screen: self
                .window()
                .is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::FullScreen)),
            activates_window,
        }
    }

    pub(super) fn press_main_button(&self, event: &NSEvent) {
        let with_control = event
            .modifierFlags()
            .contains(NSEventModifierFlags::Control);
        let (button, activating_press) = {
            let mut following = self.ivars().following.borrow_mut();
            let button = following.main_button.pressed(with_control);
            (button, following.activating_press.take())
        };
        if button == PointerButton::Secondary {
            self.press_secondary_button(event);
            return;
        }
        let place = self.press_place(event, activating_press == Some(event.eventNumber()));
        let goes = self
            .ivars()
            .following
            .borrow_mut()
            .window_moving
            .press(event.retain(), place);
        if goes == PressGoes::ToApp {
            self.send_mouse(event, PointerPhase::Down, Some(PointerButton::Primary));
        }
    }

    pub(super) fn press_secondary_button(&self, event: &NSEvent) {
        let held = self
            .ivars()
            .following
            .borrow_mut()
            .window_moving
            .other_button_pressed();
        if let Some(press) = held {
            self.send_mouse(&press, PointerPhase::Down, Some(PointerButton::Primary));
        }
        self.send_mouse(event, PointerPhase::Down, Some(PointerButton::Secondary));
    }

    pub(super) fn release_secondary_button(&self, event: &NSEvent) {
        self.send_mouse(event, PointerPhase::Up, Some(PointerButton::Secondary));
    }

    pub(super) fn drag_mouse(&self, event: &NSEvent) {
        let position = app_point_from_window(self, event.locationInWindow());
        let goes = self
            .ivars()
            .following
            .borrow_mut()
            .window_moving
            .drag(position);
        match goes {
            DragGoes::ToApp => self.send_mouse(event, PointerPhase::Move, None),
            DragGoes::Nowhere => {}
            DragGoes::MovesWindow(press) => {
                if let Some(window) = self.window() {
                    window.performWindowDragWithEvent(&press);
                }
            }
        }
    }

    pub(super) fn release_main_button(&self, event: &NSEvent) {
        let button = self.ivars().following.borrow_mut().main_button.released();
        if button == PointerButton::Secondary {
            self.release_secondary_button(event);
            return;
        }
        let goes = self.ivars().following.borrow_mut().window_moving.release();
        match goes {
            ReleaseGoes::ToApp => {}
            ReleaseGoes::ToAppAfter(press) => {
                self.send_mouse(&press, PointerPhase::Down, Some(PointerButton::Primary));
            }
            ReleaseGoes::Nowhere => return,
        }
        self.send_mouse(event, PointerPhase::Up, Some(PointerButton::Primary));
    }

    pub(super) fn send_mouse(
        &self,
        event: &NSEvent,
        phase: PointerPhase,
        button: Option<PointerButton>,
    ) {
        let position = app_point_from_window(self, event.locationInWindow());
        let modifiers = modifiers_of_flags(event.modifierFlags().bits());
        let told_late_by = time_since_event(event.timestamp());
        let mouse = host_input::mouse_event(phase, button, position, modifiers, told_late_by);
        let _ = self.with_host(|host, now| host.send_pointer(mouse, now));
    }
}
