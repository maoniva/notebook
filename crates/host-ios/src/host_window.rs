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
            let scroll_view =
                (self.scroll_view()).filter(|scroll_view| scroll_view.app_takes_keys_in_sheet());
            let rest = (self.ivars().keys).offer_every_press(presses, scroll_view.as_deref());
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
            self.presses_up(presses, event, false);
        }

        #[unsafe(method(pressesCancelled:withEvent:))]
        fn presses_cancelled(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            self.presses_up(presses, event, true);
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

    /// Gives the keys to `scroll_view`'s app, for as long as the window lives.
    pub fn give_keys_to(&self, scroll_view: &HostScrollView) {
        let _ = self.ivars().scroll_view.set(Weak::from(scroll_view));
    }

    fn scroll_view(&self) -> Option<Retained<HostScrollView>> {
        self.ivars().scroll_view.get().and_then(Weak::load)
    }

    fn presses_up(
        &self,
        presses: &NSSet<UIPress>,
        event: Option<&UIPressesEvent>,
        cancelled: bool,
    ) {
        let rest = (self.ivars().keys).tell_released(presses, self.scroll_view().as_deref());
        if rest.is_empty() {
            return;
        }
        let rest = NSSet::from_retained_slice(&rest);
        if cancelled {
            // SAFETY: `pressesCancelled:withEvent:` takes a set of presses and an optional event and returns nothing,
            // on UIResponder as here, and is called with the presses the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), pressesCancelled: &*rest, withEvent: event] };
        } else {
            // SAFETY: `pressesEnded:withEvent:` takes a set of presses and an optional event and returns nothing, on
            // UIResponder as here, and is called with the presses the app did not take and the event UIKit passed.
            let () = unsafe { msg_send![super(self), pressesEnded: &*rest, withEvent: event] };
        }
    }
}
