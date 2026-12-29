use std::cell::RefCell;
use std::ptr::NonNull;

use block2::RcBlock;
use host_contract::{AlertButton, AlertButtonKind, AlertField, AlertFieldCheck, PlatformAlert};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_foundation::NSString;
use objc2_ui_kit::{
    NSObjectUIAccessibility as _, UIAlertAction, UIAlertActionStyle, UIAlertController,
    UIAlertControllerStyle, UIControlEvents, UIReturnKeyType, UITextAutocapitalizationType,
    UITextAutocorrectionType, UITextField, UITextInput as _, UITextInputTraits as _,
    UITextSpellCheckingType, UIViewController,
};

use crate::scroll_view::HostScrollView;

/// An alert of `UIKit`'s that shows what the app described, and tells `scroll_view` which button is pressed and each
/// change of its field.
pub struct AlertOnScreen {
    controller: Retained<UIAlertController>,
    described: RefCell<PlatformAlert>,
    actions: Vec<Retained<UIAlertAction>>,
}

impl AlertOnScreen {
    pub fn new(scroll_view: &HostScrollView, described: PlatformAlert) -> Self {
        let mtm = scroll_view.mtm();
        let controller = UIAlertController::alertControllerWithTitle_message_preferredStyle(
            Some(&NSString::from_str(&described.title)),
            None,
            UIAlertControllerStyle::Alert,
            mtm,
        );
        if let Some(field) = &described.field {
            put_field_on(&controller, field, scroll_view);
        }
        let actions = put_actions_on(&controller, &described, scroll_view, mtm);
        let alert = Self {
            controller,
            described: RefCell::new(described),
            actions,
        };
        alert.show_what_is_described();
        alert
    }

    /// `UIKit`'s controller of the alert.
    pub fn controller(&self) -> &UIViewController {
        &self.controller
    }

    /// Raises the alert over what `presenting` shows, and says whether `UIKit` took it.
    pub fn present(&self, presenting: &UIViewController) -> bool {
        let selected = self.field().map(|field| {
            let opened_with = self.opening_text();
            RcBlock::new(move || select_all_that_is_still_as_opened(&field, &opened_with))
        });
        presenting.presentViewController_animated_completion(
            &self.controller,
            true,
            selected.as_deref(),
        );
        self.controller.presentingViewController().is_some()
    }

    /// All the text the field holds, or `None` for an alert without one.
    pub fn text(&self) -> Option<String> {
        let text = self.field()?.text();
        Some(text.map(|text| text.to_string()).unwrap_or_default())
    }

    /// Shows what the app says of the field's text: its problem in place of the alert's message, and the button the
    /// text keeps from being pressed as disabled.
    pub fn show_check(&self, check: AlertFieldCheck) {
        if let Some(field) = &mut self.described.borrow_mut().field {
            field.check = check;
        }
        self.show_what_is_described();
    }

    fn show_what_is_described(&self) {
        let described = self.described.borrow();
        for (button, action) in described.buttons.iter().zip(&self.actions) {
            action.setEnabled(!described.disables(button));
        }
        let shown = (described.field.as_ref())
            .and_then(|field| field.check.problem())
            .or(described.message.as_deref());
        self.controller
            .setMessage(shown.map(NSString::from_str).as_deref());
    }

    fn opening_text(&self) -> String {
        let described = self.described.borrow();
        (described.field.as_ref()).map_or_else(String::new, |field| field.text.clone())
    }

    fn field(&self) -> Option<Retained<UITextField>> {
        self.controller.textFields()?.firstObject()
    }
}

fn put_actions_on(
    controller: &UIAlertController,
    described: &PlatformAlert,
    scroll_view: &HostScrollView,
    mtm: MainThreadMarker,
) -> Vec<Retained<UIAlertAction>> {
    let put_action = |(place, button): (usize, &host_contract::AlertButton)| {
        let scroll_view = Weak::from(scroll_view);
        let press = RcBlock::new(move |_action: NonNull<UIAlertAction>| {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.platform_alert_closed(Some(place));
            }
        });
        let style = match button.kind {
            AlertButtonKind::Cancel => UIAlertActionStyle::Cancel,
            AlertButtonKind::Default => UIAlertActionStyle::Default,
            AlertButtonKind::Destructive => UIAlertActionStyle::Destructive,
        };
        let action = UIAlertAction::actionWithTitle_style_handler(
            Some(&NSString::from_str(&button.label)),
            style,
            Some(&press),
            mtm,
        );
        controller.addAction(&action);
        action
    };
    let actions: Vec<_> = (described.buttons.iter().enumerate())
        .map(put_action)
        .collect();
    let pressed_by_return = button_pressed_by_return(&described.buttons);
    controller.setPreferredAction(pressed_by_return.map(|index| &*actions[index]));
    actions
}

fn button_pressed_by_return(buttons: &[AlertButton]) -> Option<usize> {
    let of_kind = |kind| buttons.iter().position(|button| button.kind == kind);
    of_kind(AlertButtonKind::Default).or_else(|| of_kind(AlertButtonKind::Cancel))
}

fn put_field_on(
    controller: &UIAlertController,
    described: &AlertField,
    scroll_view: &HostScrollView,
) {
    let (text, placeholder, label) = (
        NSString::from_str(&described.text),
        NSString::from_str(&described.placeholder),
        NSString::from_str(&described.label),
    );
    let scroll_view = Weak::from(scroll_view);
    let configure = RcBlock::new(move |field: NonNull<UITextField>| {
        // SAFETY: UIKit calls this with the field it just made for the alert, which lives through the call.
        let field = unsafe { field.as_ref() };
        field.setText(Some(&text));
        field.setPlaceholder(Some(&placeholder));
        field.setAccessibilityLabel(Some(&label), field.mtm());
        field.setAutocapitalizationType(UITextAutocapitalizationType::None);
        field.setAutocorrectionType(UITextAutocorrectionType::No);
        field.setSpellCheckingType(UITextSpellCheckingType::No);
        field.setReturnKeyType(UIReturnKeyType::Done);
        let Some(scroll_view) = scroll_view.load() else {
            return;
        };
        let target: &AnyObject = scroll_view.as_ref();
        // SAFETY: the scroll view defines `alertFieldChanged:` taking the field as its one argument, and a control
        // holds its target weakly.
        unsafe {
            field.addTarget_action_forControlEvents(
                Some(target),
                sel!(alertFieldChanged:),
                UIControlEvents::EditingChanged,
            );
        }
    });
    controller.addTextFieldWithConfigurationHandler(Some(&configure));
}

fn select_all_that_is_still_as_opened(field: &UITextField, opened_with: &str) {
    if field
        .text()
        .is_some_and(|text| text.to_string() == opened_with)
    {
        let all = field
            .textRangeFromPosition_toPosition(&field.beginningOfDocument(), &field.endOfDocument());
        field.setSelectedTextRange(all.as_deref());
    }
}
