use std::time::Instant;

use host_contract::{PointerButton, PointerPhase};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, Message};
use objc2_app_kit::{NSEvent, NSWindowStyleMask};
use objc2_foundation::{NSArray, NSAttributedString, NSPoint, NSRange, NSRect};

use super::HostContentView;
use crate::host_input::{self, KeyRoute, Typing};
use crate::key_presses::{PlatformKey, modifiers_of_flags};
use crate::text_input_client::{
    app_point_from_screen, app_point_from_window, attributed_text, clauses_of, first_rect,
    ns_range, screen_rect, text_of, utf16_range,
};
use crate::window_moving::WindowMovingPress;
use host_apple::{MarkedText, Utf16Document, Utf16Range};

impl HostContentView {
    pub(super) fn press_key(&self, event: &NSEvent) {
        let arrived = Instant::now();
        let characters = characters_of(event);
        let key = platform_key(event, &characters);
        let started = self.ivars().following.borrow().text_input_started;
        let route = self
            .with_running(|running, now| {
                let host = running.host.as_mut()?;
                Some(host_input::press_key(
                    host,
                    &mut running.keys,
                    key,
                    Typing {
                        now,
                        repeat: event.isARepeat(),
                        started,
                    },
                ))
            })
            .flatten();
        match route {
            Some(KeyRoute::ToInputSystem) => {
                self.interpretKeyEvents(&NSArray::from_slice(&[event]));
            }
            Some(KeyRoute::ToPlatform) => {
                // SAFETY: `keyDown:` takes the event, on NSView as here.
                let () = unsafe { objc2::msg_send![super(self), keyDown: event] };
            }
            Some(KeyRoute::Taken) | None => {}
        }
        self.note_key_pressed(arrived);
    }

    pub(super) fn release_key(&self, event: &NSEvent) {
        let characters = characters_of(event);
        let key = platform_key(event, &characters);
        let _ = self.with_running(|running, now| {
            if let Some(host) = running.host.as_mut() {
                host_input::release_key(host, &mut running.keys, key, now);
            }
        });
    }

    pub(super) fn press_mouse(&self, event: &NSEvent) {
        let position = app_point_from_window(self, event.locationInWindow());
        let in_full_screen = self
            .window()
            .is_some_and(|window| window.styleMask().contains(NSWindowStyleMask::FullScreen));
        let held = self
            .with_host(|host, _| host.hit_kind(position))
            .filter(|_| !in_full_screen)
            .and_then(|under| WindowMovingPress::held_at(position, under))
            .map(|press| (press, event.retain()));
        let goes_to_app = held.is_none();
        self.ivars().following.borrow_mut().window_moving_press = held;
        if goes_to_app {
            self.send_mouse(event, PointerPhase::Down, Some(PointerButton::Primary));
        }
    }

    pub(super) fn drag_mouse(&self, event: &NSEvent) {
        let held = self.ivars().following.borrow().window_moving_press.clone();
        let Some((press, pressed)) = held else {
            self.send_mouse(event, PointerPhase::Move, None);
            return;
        };
        let position = app_point_from_window(self, event.locationInWindow());
        if press.moves_window_at(position) {
            self.ivars().following.borrow_mut().window_moving_press = None;
            if let Some(window) = self.window() {
                window.performWindowDragWithEvent(&pressed);
            }
        }
    }

    pub(super) fn release_mouse(&self, event: &NSEvent) {
        let held = self
            .ivars()
            .following
            .borrow_mut()
            .window_moving_press
            .take();
        if let Some((_, pressed)) = held {
            self.send_mouse(&pressed, PointerPhase::Down, Some(PointerButton::Primary));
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
        let mouse = host_input::mouse_event(phase, button, position, modifiers);
        let _ = self.with_host(|host, now| host.send_pointer(mouse, now));
    }

    pub(super) fn insert_text(&self, string: &AnyObject, replacement_range: NSRange) {
        let text = text_of(string);
        let replacement = utf16_range(replacement_range);
        let _ = self.with_host(|host, now| {
            host.with_text_input_at(now, |document| document.insert_text(&text, replacement))
        });
    }

    pub(super) fn do_command(&self, selector: Sel) {
        let name = selector.name().to_string_lossy().into_owned();
        let _ = self.with_host(|host, now| host_input::do_command(host, &name, now));
    }

    pub(super) fn set_marked_text(
        &self,
        string: &AnyObject,
        selected_range: NSRange,
        replacement_range: NSRange,
    ) {
        let text = text_of(string);
        let clauses = clauses_of(string);
        let selected = utf16_range(selected_range).unwrap_or_default();
        let replacement = utf16_range(replacement_range);
        let _ = self.with_host(|host, now| {
            host.with_text_input_at(now, |document| {
                document.set_marked_text_in_clauses(
                    MarkedText {
                        text: &text,
                        selected_in_text: selected,
                        clauses: &clauses,
                    },
                    replacement,
                );
            })
        });
    }

    pub(super) fn unmark_text(&self) {
        let _ = self.with_host(|host, now| host.with_text_input_at(now, unmark));
    }

    pub(super) fn selected_range(&self) -> NSRange {
        ns_range(self.read_document(selected_range))
    }

    pub(super) fn marked_range(&self) -> NSRange {
        let range = self.read_document(marked_range).flatten();
        ns_range(range)
    }

    pub(super) fn has_marked_text(&self) -> bool {
        self.read_document(|document| document.marked_range().is_some())
            .unwrap_or(false)
    }

    pub(super) fn attributed_substring(
        &self,
        range: NSRange,
        actual_range: *mut NSRange,
    ) -> Option<Retained<NSAttributedString>> {
        let (text, actual) = self.read_document(|document| attributed_text(document, range))?;
        if !actual_range.is_null() {
            // SAFETY: `AppKit` passes either null or a pointer to an `NSRange` it reads after the call.
            unsafe { actual_range.write(actual) };
        }
        Some(text)
    }

    pub(super) fn first_rect_for_range(
        &self,
        range: NSRange,
        actual_range: *mut NSRange,
    ) -> NSRect {
        let Some((rect, actual)) = self.read_document(|document| first_rect(document, range))
        else {
            return NSRect::ZERO;
        };
        if !actual_range.is_null() {
            // SAFETY: as in `attributed_substring`.
            unsafe { actual_range.write(actual) };
        }
        screen_rect(self, rect)
    }

    pub(super) fn character_index_for_point(&self, point: NSPoint) -> usize {
        let point = app_point_from_screen(self, point);
        self.read_document(|document| document.units_at_point(point))
            .unwrap_or(0)
    }

    fn read_document<R>(&self, read: impl FnOnce(&Utf16Document<'_>) -> R) -> Option<R> {
        self.with_host(|host, now| host.with_text_input_at(now, |document| read(document)))
            .flatten()
    }
}

fn characters_of(event: &NSEvent) -> (String, String) {
    (
        event
            .characters()
            .map(|text| text.to_string())
            .unwrap_or_default(),
        event
            .charactersIgnoringModifiers()
            .map(|text| text.to_string())
            .unwrap_or_default(),
    )
}

fn platform_key<'a>(event: &NSEvent, characters: &'a (String, String)) -> PlatformKey<'a> {
    PlatformKey {
        key_code: event.keyCode(),
        characters: &characters.0,
        characters_ignoring_modifiers: &characters.1,
        modifier_flags: event.modifierFlags().bits(),
    }
}

pub(super) fn unmark(document: &mut Utf16Document<'_>) {
    document.unmark_text();
}

fn selected_range(document: &Utf16Document<'_>) -> Utf16Range {
    document.selected_range()
}

fn marked_range(document: &Utf16Document<'_>) -> Option<Utf16Range> {
    document.marked_range()
}
