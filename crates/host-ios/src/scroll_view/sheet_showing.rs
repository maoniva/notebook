use std::rc::Rc;

use host_apple::{ScrollerHost, SheetChange};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, Message};

use super::HostScrollView;
use crate::platform_sheet::{PlatformSheet, SheetView};
use crate::sheet_presence::{SheetPresence, SheetStep};

/// The platform sheet that shows or still moves away, if any, what the app asked of it since, and a step that waits for
/// the next layout pass because the host was busy.
#[derive(Default)]
pub struct SheetShowing {
    presence: SheetPresence,
    sheet: Option<Rc<PlatformSheet>>,
    waiting_step: Option<SheetStep>,
}

impl HostScrollView {
    pub(super) fn change_sheet(&self, change: SheetChange) {
        self.note_happening("sheet asked", &format!("{change:?}"));
        let step = self.ivars().sheet.borrow_mut().presence.asked(change);
        self.take_sheet_step(step);
    }

    /// Notes that the person dragged the sheet of this number away, and tells the app unless it had closed that sheet.
    pub fn person_dismissed_sheet(&self, number: u64) {
        self.note_happening("sheet dismissed", "");
        if self.drop_sheet(number) {
            self.leave_sheet_drawing();
        }
        let step = self.ivars().sheet.borrow_mut().presence.dismissed(number);
        self.tell_of_untold_sheet_dismissal();
        self.take_sheet_step(step);
    }

    pub(super) fn take_waiting_sheet_step(&self) {
        let step = self.ivars().sheet.borrow_mut().waiting_step.take();
        self.take_sheet_step(step);
    }

    pub(super) fn tell_of_untold_sheet_dismissal(&self) {
        if !self.ivars().sheet.borrow().presence.dismissal_is_untold() {
            return;
        }
        if self.with_host(ScrollerHost::dismiss_sheet).is_some() {
            self.ivars().sheet.borrow_mut().presence.dismissal_told();
        } else {
            self.need_layout();
        }
    }

    pub(super) fn sheet_view(&self) -> Option<Retained<SheetView>> {
        let showing = self.ivars().sheet.borrow();
        showing.sheet.as_ref().map(|sheet| sheet.view().retain())
    }

    fn drop_sheet(&self, number: u64) -> bool {
        let mut showing = self.ivars().sheet.borrow_mut();
        let dropped = showing.sheet.take_if(|sheet| sheet.number() == number);
        drop(showing);
        dropped.is_some()
    }

    fn take_sheet_step(&self, step: Option<SheetStep>) {
        let sheet = self.ivars().sheet.borrow().sheet.clone();
        match (step, sheet) {
            (Some(SheetStep::Present { height, number }), _) => {
                self.present_sheet(height, number);
            }
            (Some(SheetStep::GiveHeight { height }), Some(sheet)) => sheet.give_height(height),
            (Some(SheetStep::Dismiss), Some(sheet)) => {
                self.leave_sheet_drawing();
                let (scroll_view, number) = (Weak::new(self), sheet.number());
                sheet.dismiss(move || {
                    if let Some(scroll_view) = scroll_view.load() {
                        scroll_view.closed_sheet_left(number);
                    }
                });
            }
            (Some(SheetStep::GiveHeight { .. } | SheetStep::Dismiss) | None, _) => {}
        }
    }

    fn present_sheet(&self, height: f32, number: u64) {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            self.ivars().sheet.borrow_mut().waiting_step =
                Some(SheetStep::Present { height, number });
            self.need_layout();
            return;
        };
        let presenting = self.window().and_then(|window| window.rootViewController());
        let sheet = PlatformSheet::new(self, height, number);
        let (Some(presenting), Some(sheet)) = (presenting, sheet) else {
            drop(running);
            self.note_happening("sheet not presented", "");
            let _ = self.ivars().sheet.borrow_mut().presence.dismissed(number);
            self.tell_of_untold_sheet_dismissal();
            return;
        };
        running.drawing.draw_sheet_in(sheet.view());
        drop(running);
        let _ = self.with_host(ScrollerHost::next_sheet_is_presented);
        let sheet = Rc::new(sheet);
        self.ivars().sheet.borrow_mut().sheet = Some(Rc::clone(&sheet));
        sheet.present(&presenting);
    }

    fn leave_sheet_drawing(&self) {
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.leave_sheet();
        }
    }

    fn closed_sheet_left(&self, number: u64) {
        self.drop_sheet(number);
        let step = self.ivars().sheet.borrow_mut().presence.left(number);
        self.take_sheet_step(step);
    }
}
