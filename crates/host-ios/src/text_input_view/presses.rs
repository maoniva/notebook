use host_apple::KeyTaker;
use objc2::rc::Retained;
use objc2::{DefinedClass, msg_send};
use objc2_foundation::NSSet;
use objc2_ui_kit::{UIPress, UIPressesEvent};

use super::TextInputView;

impl TextInputView {
    pub(super) fn presses_down(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
        let composing = self
            .with_document(|document| document.marked_range().is_some())
            .unwrap_or(false);
        let passed_on = self.ivars().scroll_view.load().map_or_else(
            || presses.iter().collect(),
            |scroll_view| {
                let app_keys = &self.ivars().app_keys;
                app_keys.offer_pressed(presses, &scroll_view, composing, |taker| {
                    taker == KeyTaker::App
                })
            },
        );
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
        let passed_on: Vec<Retained<UIPress>> = self.ivars().scroll_view.load().map_or_else(
            || presses.iter().collect(),
            |scroll_view| (self.ivars().app_keys).tell_released(presses, &scroll_view),
        );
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
