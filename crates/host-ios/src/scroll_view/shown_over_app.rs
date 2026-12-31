use std::cell::OnceCell;

use block2::RcBlock;
use host_apple::{MainThreadWake, ShownByPlatformToFollow};
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, msg_send, sel};
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::{UIViewController, UIViewControllerTransitionCoordinator as _};

use super::HostScrollView;
use super::platform_alerts::AlertShowing;
use super::platform_day_pickers::DayPickerShowing;

const LOOK_AGAIN_AT_A_MOVE_SECONDS: f64 = 0.05;

/// The alert and the day picker shown over the app, and the wake whose turn of the main loop tells the app what it was
/// not told of them yet and opens the next one.
#[derive(Default)]
pub struct ShownOverApp {
    pub(super) alert: AlertShowing,
    pub(super) day_picker: DayPickerShowing,
    wake: OnceCell<MainThreadWake>,
}

impl HostScrollView {
    pub(super) fn follow_shown_by_platform(&self, to_follow: ShownByPlatformToFollow) {
        self.follow_menus(to_follow.menus);
        self.follow_shown_over_app(to_follow);
    }

    pub(super) fn follow_shown_over_app(&self, to_follow: ShownByPlatformToFollow) {
        if to_follow.alerts.closes_open {
            self.close_open_alert();
        }
        if to_follow.day_pickers.closes_open {
            self.close_open_day_picker();
        }
        if to_follow.alerts.opens_next || to_follow.day_pickers.opens_next {
            self.wake_for_shown_over_app();
        }
    }

    pub(super) fn install_wake_for_shown_over_app(&self) {
        let scroll_view = Weak::new(self);
        let wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.tell_of_closed_and_open_next();
            }
        });
        let _ = self.ivars().shown_over_app.wake.set(wake);
    }

    pub(super) fn wake_for_shown_over_app(&self) {
        if let Some(wake) = self.ivars().shown_over_app.wake.get() {
            wake.wake();
        }
    }

    fn wake_for_shown_over_app_after_a_pause(&self) {
        let target: &AnyObject = self.as_ref();
        // SAFETY: `wakeForShownOverApp:` is a method of this class that takes one ignored object argument.
        unsafe {
            let () = msg_send![
                target,
                performSelector: sel!(wakeForShownOverApp:),
                withObject: Option::<&AnyObject>::None,
                afterDelay: LOOK_AGAIN_AT_A_MOVE_SECONDS
            ];
        }
    }

    fn tell_of_closed_and_open_next(&self) {
        self.tell_of_untold_alert_text();
        self.tell_of_closed_alert();
        self.tell_of_closed_day_picker();
        CATransaction::flush();
        let top = self.topmost_controller();
        if let Some(top) = &top
            && is_moving(top)
        {
            let scroll_view = Weak::new(self);
            let wakes_once_settled = once_settled(top, move || {
                if let Some(scroll_view) = scroll_view.load() {
                    scroll_view.wake_for_shown_over_app();
                }
            });
            if !wakes_once_settled {
                self.wake_for_shown_over_app_after_a_pause();
            }
            return;
        }
        self.open_next_alert(top.as_deref());
        self.open_next_day_picker(top.as_deref());
        self.wake_warm_up_step();
    }

    pub(super) fn lays_out_once_nothing_moves_over_app(&self) -> bool {
        let scroll_view = Weak::new(self);
        self.topmost_controller().is_some_and(|top| {
            is_moving(&top)
                && once_settled(&top, move || {
                    if let Some(scroll_view) = scroll_view.load() {
                        scroll_view.need_layout();
                    }
                })
        })
    }

    /// Whether the app takes the keys of a hardware keyboard that no text input view sees, for its controls in the
    /// platform sheet: the sheet shows and is not being dismissed for the app, and nothing of the platform's, such as
    /// a menu or an alert, is open over it.
    pub fn app_takes_keys_in_sheet(&self) -> bool {
        let top_view = self.topmost_controller().and_then(|top| top.view());
        (self.sheet_view().filter(|sheet| !sheet.is_gone_or_closed()))
            .is_some_and(|sheet| top_view.is_some_and(|top| *top == **sheet))
            && self.button_of_open_menu().is_none()
            && !self.has_text_input_with_the_keys()
    }

    fn topmost_controller(&self) -> Option<Retained<UIViewController>> {
        let mut top = self.window()?.rootViewController()?;
        while let Some(presented) = top.presentedViewController() {
            top = presented;
        }
        Some(top)
    }

    pub(super) fn close_for_app(
        &self,
        name: &'static str,
        shown: &UIViewController,
        is_open: impl Fn(&Self) -> bool + Clone + 'static,
        closed: impl Fn(&Self) + Clone + 'static,
    ) {
        let scroll_view = Weak::new(self);
        if is_moving(shown) {
            let (scroll_view, moving) = (scroll_view.clone(), Weak::from(shown));
            let (is_open, closed) = (is_open.clone(), closed.clone());
            let closes_once_settled = once_settled(shown, move || {
                if let (Some(scroll_view), Some(shown)) = (scroll_view.load(), moving.load())
                    && shown.presentingViewController().is_some()
                    && is_open(&scroll_view)
                {
                    scroll_view.close_for_app(name, &shown, is_open.clone(), closed.clone());
                }
            });
            if closes_once_settled {
                return;
            }
        }
        if shown.isBeingDismissed() {
            self.note_happening("closes by the person's hand", name);
            return;
        }
        self.note_happening("closed for the app", name);
        let gone = RcBlock::new(move || {
            if let Some(scroll_view) = scroll_view.load()
                && is_open(&scroll_view)
            {
                closed(&scroll_view);
            }
        });
        shown.dismissViewControllerAnimated_completion(false, Some(&gone));
    }
}

fn is_moving(controller: &UIViewController) -> bool {
    controller.isBeingPresented() || controller.isBeingDismissed()
}

fn once_settled(moving: &UIViewController, settled: impl Fn() + 'static) -> bool {
    moving.transitionCoordinator().is_some_and(|coordinator| {
        coordinator
            .animateAlongsideTransition_completion(None, Some(&RcBlock::new(move |_| settled())))
    })
}
