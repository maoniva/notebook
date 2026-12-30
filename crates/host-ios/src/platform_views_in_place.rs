use std::cell::RefCell;

use host_contract::{LaidPlatformView, SlotKey};
use objc2::rc::{Retained, Weak};
use objc2::{MainThreadMarker, Message};
use objc2_ui_kit::UIView;

use crate::text_input_view::TextInputView;
use crate::views_by_slot::ViewsBySlot;

mod paste_control;
mod segmented_control;
mod view_in_place;

pub use segmented_control::{HostSegmentedControl, SegmentedControlSizes};
use view_in_place::ViewInPlace;

/// The platform's views that the last frame of one area, the app's or the platform sheet's, laid among its drawing: its
/// paste controls and segmented controls, each found again by its slot's key, so that one that scrolls out of sight
/// leaves the others, and a finger on them, as they were.
///
/// Right over each lies a view that takes no touch, for the surfaces of what the app draws over it.
pub struct PlatformViewsInPlace {
    root: Weak<UIView>,
    under_all: Retained<UIView>,
    target: Retained<TextInputView>,
    views: RefCell<ViewsBySlot<ViewInPlace>>,
    mtm: MainThreadMarker,
}

impl PlatformViewsInPlace {
    /// None shown yet, to lie on `root`, the window's root view or the platform sheet's, with `target` telling the app
    /// what the person does in them. They go over what is on the root already, and what is put on it afterwards, such as a
    /// lifted row, lies over them all. The root holds these views, and they do not hold it.
    pub fn on(root: &UIView, target: &TextInputView, mtm: MainThreadMarker) -> Self {
        let under_all = UIView::new(mtm);
        under_all.setHidden(true);
        root.addSubview(&under_all);
        Self {
            root: Weak::from(root),
            under_all,
            target: target.retain(),
            views: RefCell::default(),
            mtm,
        }
    }

    /// The view they lie on, while it is there.
    pub fn root(&self) -> Option<Retained<UIView>> {
        self.root.load()
    }

    /// Lays a view for each of `laid`, from back to front, in the root view's coordinates, and hides those whose slot is
    /// gone. Once the root is gone it does nothing, as every view lay in it.
    pub fn place(&self, laid: &[LaidPlatformView]) {
        let Some(root) = self.root() else {
            return;
        };
        let mut views = self.views.borrow_mut();
        let slots: Vec<SlotKey> = laid.iter().map(|laid| laid.key).collect();
        views.follow(
            &slots,
            |_| ViewInPlace::new(&self.target, self.mtm),
            |view, under| {
                let under = under.map_or(&*self.under_all, ViewInPlace::over);
                view.put_over(under, &root);
            },
        );
        for ((_, view), laid) in views.shown().zip(laid) {
            view.place(laid);
        }
        for view in views.gone() {
            view.hide();
        }
    }

    /// Calls `call` with the view that lies right over the one at `slot`, under those in front of it, if that is laid.
    pub fn with_view_over(&self, slot: SlotKey, call: impl FnOnce(&UIView)) {
        let views = self.views.borrow();
        if let Some((_, view)) = views.shown().find(|(key, _)| *key == slot) {
            call(view.over());
        }
    }
}

impl std::fmt::Debug for PlatformViewsInPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlatformViewsInPlace")
            .finish_non_exhaustive()
    }
}
