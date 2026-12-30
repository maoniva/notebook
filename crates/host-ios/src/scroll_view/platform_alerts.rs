use std::cell::{Cell, RefCell};
use std::rc::Rc;

use host_apple::ScrollerHost;
use host_contract::AlertAnswer;
use objc2::DefinedClass;
use objc2_ui_kit::UIViewController;

use super::HostScrollView;
use crate::platform_alert::AlertOnScreen;

/// The alert that is open, if any, whether the app is yet to be told of a change of its field's text, and how the last
/// one closed until the app was told.
#[derive(Default)]
pub struct AlertShowing {
    open: RefCell<Option<Rc<AlertOnScreen>>>,
    text_is_untold: Cell<bool>,
    untold_answer: RefCell<Option<AlertAnswer>>,
}

impl HostScrollView {
    fn open_alert(&self) -> Option<Rc<AlertOnScreen>> {
        self.ivars().shown_over_app.alert.open.borrow().clone()
    }

    pub(super) fn open_next_alert(&self, top: Option<&UIViewController>) {
        let Some(described) = self.with_host(ScrollerHost::take_alert_to_open).flatten() else {
            return;
        };
        let title = described.title.clone();
        let alert = Rc::new(AlertOnScreen::new(self, described));
        let showing = &self.ivars().shown_over_app.alert.open;
        *showing.borrow_mut() = Some(Rc::clone(&alert));
        if !top.is_some_and(|top| alert.present(top)) {
            showing.take();
            self.note_happening("alert not shown", &title);
            self.with_host(ScrollerHost::alert_not_shown);
        }
    }

    pub(super) fn close_open_alert(&self) {
        let Some(alert) = self.open_alert() else {
            return;
        };
        let closing = Rc::clone(&alert);
        let is_open = move |scroll_view: &Self| {
            (scroll_view.open_alert()).is_some_and(|open| Rc::ptr_eq(&open, &closing))
        };
        self.close_for_app("alert", alert.controller(), is_open, |scroll_view| {
            scroll_view.platform_alert_closed(None);
        });
    }

    /// Tells the app the open alert closed, with the button at `place` among the app's pressed, or none.
    pub fn platform_alert_closed(&self, place: Option<usize>) {
        let Some(alert) = self.ivars().shown_over_app.alert.open.take() else {
            return;
        };
        let answer = AlertAnswer {
            button: place,
            text: alert.text(),
        };
        *self.ivars().shown_over_app.alert.untold_answer.borrow_mut() = Some(answer);
        self.tell_of_closed_alert();
    }

    pub(super) fn tell_of_closed_alert(&self) {
        let Some(answer) = self.ivars().shown_over_app.alert.untold_answer.take() else {
            return;
        };
        let told = self.with_host(|host, now| host.alert_closed(answer.clone(), now));
        if told.is_none() {
            *self.ivars().shown_over_app.alert.untold_answer.borrow_mut() = Some(answer);
            self.wake_for_shown_over_app();
        }
        self.wake_warm_up_step();
    }

    pub(super) fn tell_of_alert_text(&self) {
        let Some(alert) = self.open_alert() else {
            return;
        };
        let text = alert.text().unwrap_or_default();
        match self.with_host(|host, now| host.alert_text_changed(text, now)) {
            Some(Some(check)) => alert.show_check(check),
            Some(None) => {}
            None => {
                self.ivars().shown_over_app.alert.text_is_untold.set(true);
                self.wake_for_shown_over_app();
            }
        }
    }

    pub(super) fn tell_of_untold_alert_text(&self) {
        if self.ivars().shown_over_app.alert.text_is_untold.take() {
            self.tell_of_alert_text();
        }
    }
}
