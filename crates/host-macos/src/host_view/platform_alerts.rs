use std::rc::Rc;

use host_apple::{AlertsToFollow, MainThreadWake, ScrollerHost};
use host_contract::AlertAnswer;
use objc2::rc::Weak;
use objc2::runtime::Sel;
use objc2::{DefinedClass, MainThreadOnly, sel};
use objc2_app_kit::{NSTextViewDidChangeSelectionNotification, NSWindow};
use objc2_foundation::NSNotificationCenter;

use super::HostContentView;
use crate::alert_buttons::AlertButtonKey;
use crate::field_editing::FieldEditing;
use crate::platform_alert::AlertOnWindow;

/// The alert of `AppKit`'s that is open, how the last one closed until the app was told, and the wake for a turn of the
/// main run loop that holds nothing of the app's. That turn tells the app what it was not told yet and opens the next
/// alert.
#[derive(Debug, Default)]
pub struct AlertShowing {
    wake: Option<MainThreadWake>,
    open: Option<Rc<AlertOnWindow>>,
    untold_answer: Option<AlertAnswer>,
}

impl HostContentView {
    pub(super) fn install_alert_wake(&self) {
        let content_view = Weak::new(self);
        let alert_wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.tell_of_and_open_alerts();
            }
        });
        self.ivars().following.borrow_mut().alert.wake = Some(alert_wake);
    }

    pub(super) fn watch_text_composed_in_fields(&self) {
        // SAFETY: the content view answers `alertFieldSelectionChanged:` with the notification as its one argument, on
        // the main thread, where `AppKit` posts it, and the center holds an observer weakly. The name is a constant
        // `AppKit` defines before any code runs and never frees.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self,
                sel!(alertFieldSelectionChanged:),
                Some(NSTextViewDidChangeSelectionNotification),
                None,
            );
        }
    }

    pub(super) fn follow_alerts(&self, alerts: AlertsToFollow) {
        if alerts.closes_open {
            self.close_open_alert();
        }
        if alerts.opens_next {
            self.wake_for_alerts();
        }
    }

    pub(super) fn close_open_alert(&self) {
        if let Some(alert) = self.open_alert()
            && !alert.close()
        {
            self.platform_alert_closed(None);
        }
    }

    pub(super) fn has_open_alert(&self) -> bool {
        self.ivars().following.borrow().alert.open.is_some()
    }

    pub(super) fn open_alert_follows_appearance_of(&self, window: &NSWindow) {
        if let Some(alert) = self.open_alert() {
            alert.follow_appearance_of(window);
        }
    }

    pub(super) fn edit_field_of_open_alert(&self, editing: FieldEditing) {
        if let Some(alert) = self.open_alert() {
            alert.edit_field(editing);
            self.tell_of_alert_text();
        }
    }

    pub(super) fn press_alert_button_for(&self, selector: Sel) -> bool {
        let key = if selector == sel!(insertNewline:) {
            AlertButtonKey::Return
        } else if selector == sel!(cancelOperation:) {
            AlertButtonKey::Escape
        } else {
            return false;
        };
        if let Some(alert) = self.open_alert() {
            alert.press_button_of(key);
        }
        true
    }

    pub(super) fn open_alert_has_field(&self) -> bool {
        self.open_alert().is_some_and(|alert| alert.has_field())
    }

    fn open_alert(&self) -> Option<Rc<AlertOnWindow>> {
        self.ivars().following.borrow().alert.open.clone()
    }

    fn wake_for_alerts(&self) {
        let alert_wake = self.ivars().following.borrow().alert.wake;
        if let Some(alert_wake) = alert_wake {
            alert_wake.wake();
        }
    }

    fn tell_of_and_open_alerts(&self) {
        self.tell_of_alert_text();
        self.tell_of_closed_alert();
        if let Some(described) = self.with_host(ScrollerHost::take_alert_to_open).flatten() {
            if let Some(window) = self.window() {
                let alert = Rc::new(AlertOnWindow::new(self, described));
                self.ivars().following.borrow_mut().alert.open = Some(Rc::clone(&alert));
                alert.open_on(&window, self);
            } else {
                self.with_host(ScrollerHost::alert_not_shown);
            }
        }
        self.go_on_warming_up();
    }

    /// Tells the app the open alert closed, with the button at `place` among the app's pressed, or none.
    pub fn platform_alert_closed(&self, place: Option<usize>) {
        let Some(alert) = self.ivars().following.borrow_mut().alert.open.take() else {
            return;
        };
        let answer = AlertAnswer {
            button: place,
            text: alert.text(),
        };
        self.ivars().following.borrow_mut().alert.untold_answer = Some(answer);
        self.tell_of_closed_alert();
    }

    fn tell_of_closed_alert(&self) {
        let untold_answer = self
            .ivars()
            .following
            .borrow_mut()
            .alert
            .untold_answer
            .take();
        let Some(answer) = untold_answer else {
            return;
        };
        let told = self.with_host(|host, now| host.alert_closed(answer.clone(), now));
        if told.is_none() {
            self.ivars().following.borrow_mut().alert.untold_answer = Some(answer);
            self.wake_for_alerts();
        }
        self.go_on_warming_up();
    }

    pub(super) fn tell_of_alert_text(&self) {
        let Some(alert) = self.open_alert() else {
            return;
        };
        let Some(text) = alert.text_yet_to_be_checked() else {
            return;
        };
        match self.with_host(|host, now| host.alert_text_changed(text.clone(), now)) {
            Some(Some(check)) => alert.show_check(text, check),
            Some(None) => alert.keep_as_checked(text),
            None => self.wake_for_alerts(),
        }
    }

    pub(super) fn follow_selection_in_alert_field(&self) {
        let changed =
            (self.open_alert()).is_some_and(|alert| alert.text_yet_to_be_checked().is_some());
        if changed {
            self.wake_for_alerts();
        }
    }
}
