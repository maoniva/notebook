use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use block2::RcBlock;
use host_apple::{AlertsToFollow, MainThreadWake, MenusToFollow, ScrollerHost};
use host_contract::{AlertAnswer, App};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly};
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::{UIViewController, UIViewControllerTransitionCoordinator as _};

use super::HostScrollView;
use crate::platform_alert::AlertOnScreen;

/// The alert that is open, if any, how the last one closed until the app was told, and the wake whose turn of the
/// main loop tells the app so and opens the next one.
#[derive(Default)]
pub struct AlertShowing {
    open: RefCell<Option<Rc<AlertOnScreen>>>,
    untold_answer: RefCell<Option<AlertAnswer>>,
    alert_wake: OnceCell<MainThreadWake>,
}

pub struct MenusAndAlertsToFollow {
    pub(super) menus: MenusToFollow,
    pub(super) alerts: AlertsToFollow,
}

impl MenusAndAlertsToFollow {
    pub fn of(host: &mut ScrollerHost<Box<dyn App>>) -> Self {
        Self {
            menus: host.take_menus_to_follow(),
            alerts: host.take_alerts_to_follow(),
        }
    }
}

impl HostScrollView {
    pub(super) fn follow_menus_and_alerts(&self, to_follow: &MenusAndAlertsToFollow) {
        self.follow_menus(to_follow.menus);
        self.follow_alerts(to_follow.alerts);
    }

    pub(super) fn install_alert_wake(&self) {
        let scroll_view = Weak::new(self);
        let alert_wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.tell_of_closed_and_open_next_alert();
            }
        });
        let _ = self.ivars().alert.alert_wake.set(alert_wake);
    }

    pub(super) fn follow_alerts(&self, alerts: AlertsToFollow) {
        if alerts.closes_open
            && let Some(alert) = self.open_alert()
        {
            self.close_alert(&alert);
        }
        if alerts.opens_next {
            self.wake_for_alerts();
        }
    }

    fn wake_for_alerts(&self) {
        if let Some(alert_wake) = self.ivars().alert.alert_wake.get() {
            alert_wake.wake();
        }
    }

    fn open_alert(&self) -> Option<Rc<AlertOnScreen>> {
        self.ivars().alert.open.borrow().clone()
    }

    fn tell_of_closed_and_open_next_alert(&self) {
        self.tell_of_closed_alert();
        CATransaction::flush();
        let top = self.topmost_controller();
        if let Some(top) = &top
            && is_moving(top)
        {
            let scroll_view = Weak::new(self);
            once_settled(top, move || {
                if let Some(scroll_view) = scroll_view.load() {
                    scroll_view.wake_for_alerts();
                }
            });
            return;
        }
        if let Some(described) = self.with_host(ScrollerHost::take_alert_to_open).flatten() {
            let title = described.title.clone();
            let alert = Rc::new(AlertOnScreen::new(self, described));
            *self.ivars().alert.open.borrow_mut() = Some(Rc::clone(&alert));
            if !top.is_some_and(|top| alert.present(&top)) {
                self.ivars().alert.open.take();
                self.note_happening("alert not shown", &title);
                self.with_host(ScrollerHost::alert_not_shown);
            }
        }
        self.wake_warm_up_step();
    }

    fn topmost_controller(&self) -> Option<Retained<UIViewController>> {
        let mut top = self.window()?.rootViewController()?;
        while let Some(presented) = top.presentedViewController() {
            top = presented;
        }
        Some(top)
    }

    fn close_alert(&self, alert: &Rc<AlertOnScreen>) {
        let controller = alert.controller();
        if controller.isBeingDismissed() {
            self.note_happening("alert closes by its button", "");
            return;
        }
        let scroll_view = Weak::new(self);
        let is_open = move |scroll_view: &Self, alert: &Rc<AlertOnScreen>| {
            (scroll_view.open_alert()).is_some_and(|open| Rc::ptr_eq(&open, alert))
        };
        if controller.isBeingPresented()
            && let Some(coordinator) = controller.transitionCoordinator()
        {
            let closed = Rc::clone(alert);
            let scroll_view = scroll_view.clone();
            let closes_once_presented = coordinator.animateAlongsideTransition_completion(
                None,
                Some(&RcBlock::new(move |_| {
                    if let Some(scroll_view) = scroll_view.load()
                        && is_open(&scroll_view, &closed)
                    {
                        scroll_view.close_alert(&closed);
                    }
                })),
            );
            if closes_once_presented {
                return;
            }
        }
        let gone = RcBlock::new({
            let alert = Rc::clone(alert);
            move || {
                if let Some(scroll_view) = scroll_view.load()
                    && is_open(&scroll_view, &alert)
                {
                    scroll_view.platform_alert_closed(None);
                }
            }
        });
        controller.dismissViewControllerAnimated_completion(false, Some(&gone));
    }

    /// Tells the app the open alert closed, with the button at `place` among the app's pressed, or none.
    pub fn platform_alert_closed(&self, place: Option<usize>) {
        let Some(alert) = self.ivars().alert.open.take() else {
            return;
        };
        let answer = AlertAnswer {
            button: place,
            text: alert.text(),
        };
        *self.ivars().alert.untold_answer.borrow_mut() = Some(answer);
        self.tell_of_closed_alert();
    }

    fn tell_of_closed_alert(&self) {
        let Some(answer) = self.ivars().alert.untold_answer.take() else {
            return;
        };
        let told = self.with_host(|host, now| host.alert_closed(answer.clone(), now));
        if told.is_none() {
            *self.ivars().alert.untold_answer.borrow_mut() = Some(answer);
            self.wake_for_alerts();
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
            None => eprintln!(
                "notebook: the app was not told of the text in an alert's field: the host was busy"
            ),
        }
    }
}

fn is_moving(controller: &UIViewController) -> bool {
    controller.isBeingPresented() || controller.isBeingDismissed()
}

fn once_settled(moving: &UIViewController, settled: impl Fn() + 'static) {
    let settled = Rc::new(settled);
    let on_completion = Rc::clone(&settled);
    let coordinator = moving.transitionCoordinator();
    let follows = coordinator.is_some_and(|coordinator| {
        coordinator.animateAlongsideTransition_completion(
            None,
            Some(&RcBlock::new(move |_| on_completion())),
        )
    });
    if !follows {
        settled();
    }
}
