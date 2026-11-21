use std::cell::OnceCell;

use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSObject;
use objc2_ui_kit::{UIResponder, UIView};

use super::HostScrollView;

pub struct RootViewIvars {
    scroll_view: OnceCell<Weak<HostScrollView>>,
}

define_class!(
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostRootView"]
    #[ivars = RootViewIvars]
    pub struct HostRootView;

    impl HostRootView {
        #[unsafe(method(layoutSubviews))]
        fn layout_subviews(&self) {
            // SAFETY: `layoutSubviews` takes no arguments and returns nothing, on UIView as here.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            if let Some(scroll_view) = self.ivars().scroll_view.get().and_then(Weak::load) {
                scroll_view.lay_out();
            }
        }

        #[unsafe(method(safeAreaInsetsDidChange))]
        fn safe_area_insets_did_change(&self) {
            // SAFETY: `safeAreaInsetsDidChange` takes no arguments and returns nothing, on UIView as here.
            let () = unsafe { msg_send![super(self), safeAreaInsetsDidChange] };
            self.setNeedsLayout();
        }
    }
);

impl HostRootView {
    /// The root view of the app's scene, `frame` large, which does not scroll and runs the host's layout pass: each
    /// scroll view marks it as needing layout as it moves, so every scroller's move is drawn in the commit that shows
    /// it.
    pub fn new(mtm: MainThreadMarker, frame: CGRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RootViewIvars {
            scroll_view: OnceCell::new(),
        });
        // SAFETY: `initWithFrame:` is UIView's designated initialiser, and takes a rectangle.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    /// Runs `scroll_view`'s layout pass in each of its own.
    pub fn lay_out_with(&self, scroll_view: &HostScrollView) {
        let _ = self.ivars().scroll_view.set(Weak::from(scroll_view));
    }
}
