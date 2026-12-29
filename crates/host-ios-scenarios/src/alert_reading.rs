use std::fmt::Write as _;

use objc2::Message;
use objc2::rc::Retained;
use objc2_ui_kit::{
    UIAlertActionStyle, UIAlertController, UITextField, UITextInput, UITextPosition,
    UITraitEnvironment, UIUserInterfaceStyle, UIView, UIViewController,
};

use super::hooks::documents;
use super::json_text::quoted;

/// The alert of `UIKit`'s that shows in `view`'s window as `UIKit` holds it, for a scenario to read: its words, its
/// buttons with how each looks and whether it can be pressed, its field, and how many controllers show under it. It goes
/// to `Documents/alert.json` in the app's container, and is `null` when none shows.
pub fn write_alert(view: &UIView) {
    let _ = std::fs::write(documents().join("alert.json"), alert_reading(view));
}

fn alert_reading(view: &UIView) -> String {
    let Some((alert, controllers_under)) = shown_alert(view) else {
        return "null".to_owned();
    };
    let words = |text: Option<Retained<objc2_foundation::NSString>>| {
        text.map_or_else(|| "null".to_owned(), |text| quoted(&text.to_string()))
    };
    let buttons: Vec<String> = alert
        .actions()
        .iter()
        .map(|action| {
            let look = match action.style() {
                UIAlertActionStyle::Cancel => "cancel",
                UIAlertActionStyle::Destructive => "destructive",
                _ => "default",
            };
            format!(
                "{{\"label\": {}, \"look\": \"{look}\", \"enabled\": {}}}",
                words(action.title()),
                action.isEnabled()
            )
        })
        .collect();
    // SAFETY: `traitCollection` is read on the main thread, where a view lives, from a valid controller, and gives a
    // valid trait collection whose `userInterfaceStyle` is a plain enumeration.
    let dark =
        unsafe { alert.traitCollection().userInterfaceStyle() } == UIUserInterfaceStyle::Dark;
    let mut json = format!(
        "{{\"title\": {}, \"message\": {}, \"buttons\": [{}], \"dark\": {dark}, \"controllers_under\": {controllers_under}",
        words(alert.title()),
        words(alert.message()),
        buttons.join(", ")
    );
    if let Some(field) = field_of(&alert) {
        let _ = write!(json, ", \"field\": {}", field_reading(&field));
    }
    json.push('}');
    json
}

/// Puts `text` over the selection of the shown alert's field by `replaceRange:withText:`, a change no key makes, as
/// dictation's are, which no scenario can speak.
pub fn replace_selection_in_alert_field(view: &UIView, text: &str) {
    if let Some((alert, _)) = shown_alert(view)
        && let Some(field) = field_of(&alert)
        && let Some(selected) = field.selectedTextRange()
    {
        field.replaceRange_withText(&selected, &objc2_foundation::NSString::from_str(text));
    }
}

fn shown_alert(view: &UIView) -> Option<(Retained<UIAlertController>, usize)> {
    let mut top: Retained<UIViewController> = view.window()?.rootViewController()?;
    let mut controllers_under = 0;
    while let Some(presented) = top.presentedViewController() {
        top = presented;
        controllers_under += 1;
    }
    let alert = top.retain().downcast::<UIAlertController>().ok()?;
    Some((alert, controllers_under))
}

fn field_of(alert: &UIAlertController) -> Option<Retained<UITextField>> {
    alert.textFields()?.firstObject()
}

fn field_reading(field: &UITextField) -> String {
    let start = field.beginningOfDocument();
    let units = |position: &UITextPosition| field.offsetFromPosition_toPosition(&start, position);
    let range = |range: Option<Retained<objc2_ui_kit::UITextRange>>| {
        range.map_or_else(
            || "null".to_owned(),
            |range| format!("[{}, {}]", units(&range.start()), units(&range.end())),
        )
    };
    format!(
        "{{\"text\": {}, \"selection\": {}, \"marked\": {}, \"has_keyboard\": {}}}",
        quoted(
            &field
                .text()
                .map(|text| text.to_string())
                .unwrap_or_default()
        ),
        range(field.selectedTextRange()),
        range(field.markedTextRange()),
        field.isFirstResponder()
    )
}
