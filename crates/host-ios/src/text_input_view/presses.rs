use host_apple::KeyTaker;
use host_contract::{EventOutcome, KeyState};
use objc2::{DefinedClass, MainThreadOnly, msg_send};
use objc2_foundation::NSSet;
use objc2_ui_kit::{UIPress, UIPressesEvent};

use super::TextInputView;
use crate::key_presses::key_event;

impl TextInputView {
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
}
