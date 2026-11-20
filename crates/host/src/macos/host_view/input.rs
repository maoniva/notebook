use std::time::Instant;

use host_contract::{PointerButton, PointerPhase};
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2_app_kit::NSEvent;
use objc2_foundation::{NSArray, NSAttributedString, NSPoint, NSRange, NSRect};

use super::HostContentView;
use crate::apple::{MarkedText, Utf16Document, Utf16Range};
use crate::macos::host_input::{self, KeyRoute, Typing};
use crate::macos::key_presses::{PlatformKey, modifiers_of_flags};
use crate::macos::text_input_client::{
    app_point_from_screen, app_point_from_window, attributed_text, clauses_of, first_rect,
    ns_range, screen_rect, text_of, utf16_range,
};

impl HostContentView {
    /// A key went down: the app or the text input system takes it, as `host_input::press_key` decides, or it goes
    /// back to `AppKit`, as for a shortcut of the menu's. The press is noted in the frame log once it is handled.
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

    /// A key went up: the app hears of it if it had its press.
    pub(super) fn release_key(&self, event: &NSEvent) {
        let characters = characters_of(event);
        let key = platform_key(event, &characters);
        let _ = self.with_running(|running, now| {
            if let Some(host) = running.host.as_mut() {
                host_input::release_key(host, &mut running.keys, key, now);
            }
        });
    }

    /// The mouse did something at the event's place.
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

/// Keeps the composing text as ordinary text.
pub(super) fn unmark(document: &mut Utf16Document<'_>) {
    document.unmark_text();
}

fn selected_range(document: &Utf16Document<'_>) -> Utf16Range {
    document.selected_range()
}

fn marked_range(document: &Utf16Document<'_>) -> Option<Utf16Range> {
    document.marked_range()
}
