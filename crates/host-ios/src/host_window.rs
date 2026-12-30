use std::cell::OnceCell;

use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSSet};
use objc2_ui_kit::{UIPress, UIPressesEvent, UIResponder, UIView, UIWindow, UIWindowScene};

use crate::key_presses::KeysAppTook;
use crate::scroll_view::HostScrollView;

#[derive(Default)]
pub struct WindowIvars {
    scroll_view: OnceCell<Weak<HostScrollView>>,
    keys: KeysAppTook,
}

define_class!(
    #[unsafe(super(UIWindow, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostWindow"]
    #[ivars = WindowIvars]
    pub struct HostWindow;

    impl HostWindow {
        #[unsafe(method(pressesBegan:withEvent:))]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            let taker = (self.scroll_view())
                .filter(|scroll_view| scroll_view.leaves_keys_to_sheet());
            let rest = taker.map_or_else(
                || presses.iter().collect(),
                |scroll_view| {
                    (self.ivars().keys).offer_pressed(presses, &scroll_view, false, |_| true)
                },
            );
            if !rest.is_empty() {
                let rest = NSSet::from_retained_slice(&rest);
                // SAFETY: `pressesBegan:withEvent:` takes a set of presses and an optional event and returns nothing,
                // on UIResponder as here, and is called with the presses the app did not take and the event UIKit
                // passed.
                let () = unsafe { msg_send![super(self), pressesBegan: &*rest, withEvent: event] };
            }
        }

        #[unsafe(method(pressesEnded:withEvent:))]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            let rest = self.tell_released(presses);
            if !rest.is_empty() {
                let rest = NSSet::from_retained_slice(&rest);
                // SAFETY: `pressesEnded:withEvent:` takes a set of presses and an optional event and returns nothing,
                // on UIResponder as here, and is called with the presses the app did not take and the event UIKit
                // passed.
                let () = unsafe { msg_send![super(self), pressesEnded: &*rest, withEvent: event] };
            }
        }

        #[unsafe(method(pressesCancelled:withEvent:))]
        fn presses_cancelled(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            let rest = self.tell_released(presses);
            if !rest.is_empty() {
                let rest = NSSet::from_retained_slice(&rest);
                // SAFETY: `pressesCancelled:withEvent:` takes a set of presses and an optional event and returns
                // nothing, on UIResponder as here, and is called with the presses the app did not take and the event
                // UIKit passed.
                let () =
                    unsafe { msg_send![super(self), pressesCancelled: &*rest, withEvent: event] };
            }
        }
    }
);

impl HostWindow {
    /// The window of `scene`, which gives the app the hardware keys no text input view is there to see: while a sheet
    /// shows with nothing of the platform's over it and no text input view is first responder, `UIKit` hands them to the
    /// window, and Tab, the arrows and every other key go to the app, whose keyboard's focus is on a control.
    pub fn new(mtm: MainThreadMarker, scene: &UIWindowScene) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(WindowIvars::default());
        // SAFETY: `initWithWindowScene:` is an initialiser of UIWindow's, and takes the scene it is shown in.
        unsafe { msg_send![super(this), initWithWindowScene: scene] }
    }

    /// Gives the keys to `scroll_view`'s app.
    pub fn give_keys_to(&self, scroll_view: &HostScrollView) {
        let _ = self.ivars().scroll_view.set(Weak::from(scroll_view));
    }

    fn scroll_view(&self) -> Option<Retained<HostScrollView>> {
        self.ivars().scroll_view.get().and_then(Weak::load)
    }

    fn tell_released(&self, presses: &NSSet<UIPress>) -> Vec<Retained<UIPress>> {
        self.scroll_view().map_or_else(
            || presses.iter().collect(),
            |scroll_view| self.ivars().keys.tell_released(presses, &scroll_view),
        )
    }
}
