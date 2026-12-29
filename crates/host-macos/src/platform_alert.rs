use std::cell::RefCell;

use block2::RcBlock;
use host_contract::{AlertButton, AlertField, AlertFieldCheck, PlatformAlert};
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSAlert, NSAppearanceCustomization as _, NSButton, NSModalResponse,
    NSModalResponseStop, NSTextField, NSWindow,
};
use objc2_foundation::{NSSize, NSString};

use crate::alert_buttons::{AlertButtonKey, AlertButtonsPlaced};
use crate::field_editing::FieldEditing;
use crate::host_view::HostContentView;

const FIELD_WIDTH_AS_THE_ROW_OF_BUTTONS: f64 = 228.0;

/// An alert of `AppKit`'s that shows what the app described, as a sheet on the window of `content_view`, which it tells
/// how it closed and of each change of its field.
#[derive(Debug)]
pub struct AlertOnWindow {
    alert: Retained<NSAlert>,
    described: RefCell<PlatformAlert>,
    placed: AlertButtonsPlaced,
    buttons: Vec<Retained<NSButton>>,
    field: Option<Retained<NSTextField>>,
    checked_text: RefCell<String>,
}

impl AlertOnWindow {
    pub fn new(content_view: &HostContentView, described: PlatformAlert) -> Self {
        let mtm = content_view.mtm();
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(&described.title));
        let placed = AlertButtonsPlaced::of(&described.buttons);
        let buttons = put_buttons_in(&alert, &placed, &described.buttons);
        let field = (described.field.as_ref()).map(|field| new_field(mtm, field, content_view));
        if let Some(field) = &field {
            alert.setAccessoryView(Some(field));
        }
        let opening_text = (described.field.as_ref()).map(|field| field.text.clone());
        let made = Self {
            alert,
            described: RefCell::new(described),
            placed,
            buttons,
            field,
            checked_text: RefCell::new(opening_text.unwrap_or_default()),
        };
        made.show_what_is_described();
        made
    }

    /// Opens the alert as a sheet on `window`, in its appearance, with all of the field's text selected.
    pub fn open_on(&self, window: &NSWindow, content_view: &HostContentView) {
        self.alert.layout();
        let sheet = self.alert.window();
        sheet.setPreventsApplicationTerminationWhenModal(false);
        if let Some(field) = &self.field {
            sheet.setInitialFirstResponder(Some(field));
        }
        self.follow_appearance_of(window);
        let content_view = Weak::from(content_view);
        let placed = self.placed.clone();
        let closed = RcBlock::new(move |response: NSModalResponse| {
            if let Some(content_view) = content_view.load() {
                content_view.platform_alert_closed(placed.place_pressed(response));
            }
        });
        self.alert
            .beginSheetModalForWindow_completionHandler(window, Some(&closed));
    }

    /// Ends the alert with no button pressed, and says whether it was on a window, which then tells how it closed.
    pub fn close(&self) -> bool {
        let sheet = self.alert.window();
        let window = sheet.sheetParent();
        if let Some(window) = &window {
            window.endSheet_returnCode(&sheet, NSModalResponseStop);
        }
        window.is_some()
    }

    pub fn follow_appearance_of(&self, window: &NSWindow) {
        (self.alert.window()).setAppearance(window.appearance().as_deref());
    }

    /// All the text the field holds, text still being composed included, or `None` for an alert without one.
    pub fn text(&self) -> Option<String> {
        let field = self.field.as_ref()?;
        let text =
            (field.currentEditor()).map_or_else(|| field.stringValue(), |text| text.string());
        Some(text.to_string())
    }

    /// The text the field holds, unless it is what the app was asked about last, or the alert opened with.
    ///
    /// `AppKit` says nothing of a change that an input method makes as it composes or that an undo makes, so whoever
    /// hears of anything else that comes with one asks here.
    pub fn text_yet_to_be_checked(&self) -> Option<String> {
        (self.text()).filter(|text| *text != *self.checked_text.borrow())
    }

    /// Keeps `text` as what the app was asked about last.
    pub fn keep_as_checked(&self, text: String) {
        *self.checked_text.borrow_mut() = text;
    }

    /// Shows what the app says of `text`, which the field holds: its problem in place of the alert's message, and the button the
    /// text keeps from being pressed as disabled.
    pub fn show_check(&self, text: String, check: AlertFieldCheck) {
        self.keep_as_checked(text);
        if let Some(field) = &mut self.described.borrow_mut().field {
            field.check = check;
        }
        self.show_what_is_described();
        self.alert.layout();
    }

    /// Has the field do what `editing` asks.
    pub fn edit_field(&self, editing: FieldEditing) {
        let selector = match editing {
            FieldEditing::Cut => sel!(cut:),
            FieldEditing::Copy => sel!(copy:),
            FieldEditing::Paste => sel!(paste:),
            FieldEditing::SelectAll => sel!(selectAll:),
            FieldEditing::Undo => sel!(undo:),
            FieldEditing::Redo => sel!(redo:),
        };
        if let Some(focused) = self
            .field
            .as_ref()
            .and_then(|_| self.alert.window().firstResponder())
        {
            // SAFETY: each of these selectors takes its sender as the one argument, which may be nil.
            unsafe { focused.tryToPerform_with(selector, None) };
        }
    }

    /// Presses the button `key` presses, if there is one that is not disabled.
    pub fn press_button_of(&self, key: AlertButtonKey) {
        let pressed = (self
            .placed
            .from_the_trailing_side()
            .iter()
            .zip(&self.buttons))
        .find(|(placed, _)| placed.key == key);
        if let Some((_, button)) = pressed {
            // SAFETY: `performClick:` takes any sender, which may be nil, and does nothing for a disabled button.
            unsafe { button.performClick(None) };
        }
    }

    /// Whether the alert has a field to edit.
    pub const fn has_field(&self) -> bool {
        self.field.is_some()
    }

    fn show_what_is_described(&self) {
        let described = self.described.borrow();
        for (placed, button) in (self.placed.from_the_trailing_side().iter()).zip(&self.buttons) {
            button.setEnabled(!described.disables(&described.buttons[placed.place_in_alert]));
        }
        let shown = described.words_under_title();
        self.alert
            .setInformativeText(&NSString::from_str(shown.unwrap_or_default()));
    }
}

fn put_buttons_in(
    alert: &NSAlert,
    placed: &AlertButtonsPlaced,
    described: &[AlertButton],
) -> Vec<Retained<NSButton>> {
    (placed.from_the_trailing_side().iter())
        .map(|placed| {
            let label = NSString::from_str(&described[placed.place_in_alert].label);
            let button = alert.addButtonWithTitle(&label);
            button.setHasDestructiveAction(placed.looks_destructive);
            button.setKeyEquivalent(&NSString::from_str(placed.key.equivalent()));
            button
        })
        .collect()
}

fn new_field(
    mtm: MainThreadMarker,
    described: &AlertField,
    content_view: &HostContentView,
) -> Retained<NSTextField> {
    let field = NSTextField::new(mtm);
    field.setUsesSingleLineMode(true);
    field.sizeToFit();
    field.setFrameSize(NSSize::new(
        FIELD_WIDTH_AS_THE_ROW_OF_BUTTONS,
        field.frame().size.height,
    ));
    field.setStringValue(&NSString::from_str(&described.text));
    field.setPlaceholderString(Some(&NSString::from_str(&described.placeholder)));
    field.setAccessibilityLabel(Some(&NSString::from_str(&described.label)));
    // SAFETY: the field holds its delegate weakly.
    unsafe { field.setDelegate(Some(ProtocolObject::from_ref(content_view))) };
    field
}
