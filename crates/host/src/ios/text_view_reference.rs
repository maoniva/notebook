use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::CGRect;
use objc2_foundation::NSString;
use objc2_ui_kit::{UIColor, UIFont, UITextView, UIView, UIViewAutoresizing};

use super::IOS_BODY_TEXT_SIZE;

/// The root view of a scene that shows `text` in the platform's own `UITextView` in place of the app, with the caret
/// at its start, for a scenario to compare the app with.
pub fn reference_root(
    mtm: MainThreadMarker,
    frame: CGRect,
    text: &str,
) -> (Retained<UIView>, Retained<UITextView>) {
    let root = UIView::initWithFrame(UIView::alloc(mtm), frame);
    root.setBackgroundColor(Some(&UIColor::systemBackgroundColor()));
    let text_view = UITextView::new(mtm);
    text_view.setFrame(frame);
    text_view.setAutoresizingMask(
        UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
    );
    text_view.setFont(Some(&UIFont::systemFontOfSize(f64::from(
        IOS_BODY_TEXT_SIZE,
    ))));
    text_view.setText(Some(&NSString::from_str(text)));
    root.addSubview(&text_view);
    (root, text_view)
}
