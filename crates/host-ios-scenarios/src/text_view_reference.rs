use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{NSLayoutConstraint, UIColor, UIFont, UITextView, UIView, UIViewAutoresizing};

use host_ios::IOS_BODY_TEXT_SIZE;

/// The root view of a scene that shows `text` in the platform's own `UITextView` in place of the app, with the caret
/// at its start, for a scenario to compare the app with. The text view fills the scene, or with `above_keyboard` it
/// ends at the top of the keyboard, as an app's text view does that keeps its text clear of it.
pub fn reference_root(
    mtm: MainThreadMarker,
    frame: CGRect,
    text: &str,
    above_keyboard: bool,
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
    if above_keyboard {
        end_above_keyboard(&root, &text_view);
    }
    (root, text_view)
}

fn end_above_keyboard(root: &UIView, text_view: &UITextView) {
    text_view.setTranslatesAutoresizingMaskIntoConstraints(false);
    let guide = root.keyboardLayoutGuide();
    let constraints = [
        text_view
            .topAnchor()
            .constraintEqualToAnchor(&root.topAnchor()),
        text_view
            .leadingAnchor()
            .constraintEqualToAnchor(&root.leadingAnchor()),
        text_view
            .trailingAnchor()
            .constraintEqualToAnchor(&root.trailingAnchor()),
        text_view
            .bottomAnchor()
            .constraintEqualToAnchor(&guide.topAnchor()),
    ];
    NSLayoutConstraint::activateConstraints(
        &NSArray::from_retained_slice(&constraints),
        root.mtm(),
    );
}
