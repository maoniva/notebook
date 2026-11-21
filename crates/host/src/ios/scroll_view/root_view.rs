use std::cell::OnceCell;

use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSObject;
use objc2_ui_kit::{UIBlurEffect, UIBlurEffectStyle, UIResponder, UIView, UIVisualEffectView};

use super::HostScrollView;

pub struct RootViewIvars {
    scroll_view: OnceCell<Weak<HostScrollView>>,
    status_bar_blur: Retained<UIVisualEffectView>,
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
            self.place_status_bar_blur();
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
        let blur = UIBlurEffect::effectWithStyle(UIBlurEffectStyle::SystemChromeMaterial, mtm);
        let status_bar_blur =
            UIVisualEffectView::initWithEffect(UIVisualEffectView::alloc(mtm), Some(&blur));
        status_bar_blur.setUserInteractionEnabled(false);
        let this = Self::alloc(mtm).set_ivars(RootViewIvars {
            scroll_view: OnceCell::new(),
            status_bar_blur,
        });
        // SAFETY: `initWithFrame:` is UIView's designated initialiser, and takes a rectangle.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    /// Runs `scroll_view`'s layout pass in each of its own, and blurs what it shows under the status bar.
    pub fn lay_out_with(&self, scroll_view: &HostScrollView) {
        let _ = self.ivars().scroll_view.set(Weak::from(scroll_view));
        self.insertSubview_aboveSubview(&self.ivars().status_bar_blur, scroll_view);
        self.place_status_bar_blur();
    }

    fn place_status_bar_blur(&self) {
        let blur = &self.ivars().status_bar_blur;
        let frame = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(self.bounds().size.width, self.safeAreaInsets().top),
        );
        if blur.frame() != frame {
            blur.setFrame(frame);
        }
    }
}
