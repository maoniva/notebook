use std::cell::OnceCell;

use host_contract::LaidPlatformView;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_ui_kit::{UIScrollView, UIView};

use crate::frame_drawing::UpperSurfaceHolders;
use crate::platform_views_in_place::PlatformViewsInPlace;
use crate::text_input_view::TextInputView;

/// The views that an area of our drawing has, whichever it is: the app area, or the inside of a container of the
/// platform's.
///
/// From back to front they are a text input view for the text in the area, the scroll views of the area's scrollers, a
/// view for what the app draws over the platform's selection views, which takes no finger, and the platform's paste
/// controls and segmented controls. The controls lie on the area's root view, and the others on the view that holds the
/// area's content, which is the root view too where the area does not scroll as a whole.
pub struct AreaViews {
    over_selection: Retained<UIView>,
    text_input_view: OnceCell<Retained<TextInputView>>,
    in_place: OnceCell<PlatformViewsInPlace>,
}

impl AreaViews {
    /// None laid yet, until [`Self::lay_on`].
    pub fn new(mtm: MainThreadMarker) -> Self {
        let over_selection = UIView::new(mtm);
        over_selection.setUserInteractionEnabled(false);
        Self {
            over_selection,
            text_input_view: OnceCell::new(),
            in_place: OnceCell::new(),
        }
    }

    /// Lays them, `text_input_view` among them, on `root` and on `content`, the view that holds the area's content.
    pub fn lay_on(
        &self,
        root: &UIView,
        content: &UIView,
        text_input_view: Retained<TextInputView>,
    ) {
        content.addSubview(&text_input_view);
        content.addSubview(&self.over_selection);
        let _ = (self.in_place).set(PlatformViewsInPlace::on(
            root,
            &text_input_view,
            text_input_view.mtm(),
        ));
        let _ = self.text_input_view.set(text_input_view);
    }

    /// The text input view for the text in the area.
    pub fn text_input_view(&self) -> Option<&TextInputView> {
        self.text_input_view.get().map(|view| &**view)
    }

    /// The view for what the app draws over the platform's selection views.
    pub fn over_selection(&self) -> &UIView {
        &self.over_selection
    }

    /// The views that hold the upper surfaces of what the app draws in the area.
    pub fn upper_surface_holders(&self) -> UpperSurfaceHolders<'_> {
        UpperSurfaceHolders {
            over_selection: &self.over_selection,
            in_place: self.in_place.get(),
        }
    }

    /// Lays the platform's paste controls and segmented controls in the area as `laid` says, from back to front.
    pub fn place_in_place(&self, laid: &[LaidPlatformView]) {
        if let Some(in_place) = self.in_place.get() {
            in_place.place(laid);
        }
    }

    /// Puts `scroll_view`, of a scroller of the area's, over the text input view and under what goes over the selection
    /// views, unless it lies there. The root view has its pan, which so hears of a finger on a segmented control over it
    /// too.
    pub fn hold_scroll_view(&self, scroll_view: &UIScrollView) {
        let Some(content) = self.over_selection.superview() else {
            return;
        };
        let lies_there = (scroll_view.superview())
            .is_some_and(|parent| Retained::as_ptr(&parent) == Retained::as_ptr(&content));
        if lies_there {
            return;
        }
        content.insertSubview_belowSubview(scroll_view, &self.over_selection);
        if let Some(root) = self.in_place.get().and_then(PlatformViewsInPlace::root) {
            root.addGestureRecognizer(&scroll_view.panGestureRecognizer());
        }
    }
}
