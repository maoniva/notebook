use std::cell::{Cell, RefCell};
use std::rc::Rc;

use block2::RcBlock;
use host_apple::ScrollerHost;
use host_contract::DaysSinceEpoch;
use objc2::DefinedClass;
use objc2::rc::Weak;
use objc2_ui_kit::UIViewController;

use super::HostScrollView;
use crate::platform_day_picker::{DayPickerButton, DayPickerOnScreen};

#[derive(Clone, Copy)]
struct ClosedWith {
    day_set: Option<DaysSinceEpoch>,
}

/// The day picker that is open, if any, and the day the last one closed with until the app was told.
#[derive(Default)]
pub struct DayPickerShowing {
    open: RefCell<Option<Rc<DayPickerOnScreen>>>,
    untold_answer: Cell<Option<ClosedWith>>,
}

impl HostScrollView {
    fn open_day_picker(&self) -> Option<Rc<DayPickerOnScreen>> {
        self.ivars().shown_over_app.day_picker.open.borrow().clone()
    }

    pub(super) fn open_next_day_picker(&self, top: Option<&UIViewController>) {
        let Some(described) = (self.with_host(ScrollerHost::take_day_picker_to_open)).flatten()
        else {
            return;
        };
        let picker = DayPickerOnScreen::new(self, &described).map(Rc::new);
        let showing = &self.ivars().shown_over_app.day_picker.open;
        showing.borrow_mut().clone_from(&picker);
        let presented =
            (picker.zip(top)).is_some_and(|(picker, presenting)| picker.present(presenting));
        if !presented {
            showing.take();
            self.note_happening("day picker not shown", &described.label);
            self.with_host(ScrollerHost::day_picker_not_shown);
        }
    }

    pub(super) fn close_open_day_picker(&self) {
        let Some(picker) = self.open_day_picker() else {
            return;
        };
        let closing = Rc::clone(&picker);
        let is_open = move |scroll_view: &Self| {
            (scroll_view.open_day_picker()).is_some_and(|open| Rc::ptr_eq(&open, &closing))
        };
        self.close_for_app(
            "day picker",
            picker.controller(),
            is_open,
            Self::platform_day_picker_closed,
        );
    }

    /// Lowers the open day picker, whose button `pressed` is.
    pub fn platform_day_picker_button_pressed(&self, pressed: DayPickerButton) {
        let Some(picker) = self.open_day_picker() else {
            return;
        };
        if picker.controller().isBeingDismissed() {
            return;
        }
        match pressed {
            DayPickerButton::Done => picker.set_the_day_shown(),
            DayPickerButton::Cancel => {}
        }
        let scroll_view = Weak::new(self);
        let gone = RcBlock::new(move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.platform_day_picker_closed();
            }
        });
        (picker.controller()).dismissViewControllerAnimated_completion(true, Some(&gone));
    }

    /// Tells the app the open day picker closed, with the day the person set, if they did.
    pub fn platform_day_picker_closed(&self) {
        let Some(picker) = self.ivars().shown_over_app.day_picker.open.take() else {
            return;
        };
        let untold = &self.ivars().shown_over_app.day_picker.untold_answer;
        untold.set(Some(ClosedWith {
            day_set: picker.day_set(),
        }));
        self.tell_of_closed_day_picker();
    }

    pub(super) fn tell_of_closed_day_picker(&self) {
        let untold = &self.ivars().shown_over_app.day_picker.untold_answer;
        let Some(closed_with) = untold.take() else {
            return;
        };
        let told = self.with_host(|host, now| host.day_picker_closed(closed_with.day_set, now));
        if told.is_none() {
            untold.set(Some(closed_with));
            self.wake_for_shown_over_app();
        }
        self.wake_warm_up_step();
    }
}
