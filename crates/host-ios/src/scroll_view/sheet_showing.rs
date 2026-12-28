use std::rc::Rc;

use host_apple::{ScrollerHost, SheetChange};
use objc2::DefinedClass;
use objc2::rc::Weak;

use super::HostScrollView;
use crate::platform_sheet::PlatformSheet;
use crate::sheet_presence::{SheetPresence, SheetStep};

/// The platform sheet that shows or still moves away, if any, and what the app asked of it since. Each sheet has a
/// number of its own, so that word of one that is gone is not taken for word of the next.
#[derive(Default)]
pub struct SheetShowing {
    presence: SheetPresence,
    sheet: Option<Rc<PlatformSheet>>,
    last_number: u64,
    dismissal_untold: bool,
}

impl HostScrollView {
    pub(super) fn change_sheet(&self, change: SheetChange) {
        self.note_happening("sheet asked", &format!("{change:?}"));
        let step = self.ivars().sheet.borrow_mut().presence.asked(change);
        self.take_sheet_step(step);
    }

    /// Notes that the person dragged the sheet of this number away, and tells the app.
    pub fn person_dismissed_sheet(&self, number: u64) {
        if !self.shows_sheet(number) {
            return;
        }
        self.note_happening("sheet dismissed", "");
        self.leave_sheet_drawing();
        self.ivars().sheet.borrow_mut().dismissal_untold = true;
        self.tell_of_untold_sheet_dismissal();
        self.sheet_is_gone(number);
    }

    pub(super) fn tell_of_untold_sheet_dismissal(&self) {
        if !self.ivars().sheet.borrow().dismissal_untold {
            return;
        }
        if self.with_host(ScrollerHost::dismiss_sheet).is_some() {
            self.ivars().sheet.borrow_mut().dismissal_untold = false;
        } else {
            self.need_layout();
        }
    }

    fn shows_sheet(&self, number: u64) -> bool {
        let showing = self.ivars().sheet.borrow();
        showing.sheet.is_some() && showing.last_number == number
    }

    fn take_sheet_step(&self, step: Option<SheetStep>) {
        let showing = self.ivars().sheet.borrow();
        let (sheet, number) = (showing.sheet.clone(), showing.last_number);
        drop(showing);
        match (step, sheet) {
            (Some(SheetStep::Present { height }), _) => self.present_sheet(height),
            (Some(SheetStep::GiveHeight { height }), Some(sheet)) => sheet.give_height(height),
            (Some(SheetStep::Dismiss), Some(sheet)) => {
                self.leave_sheet_drawing();
                let scroll_view = Weak::new(self);
                sheet.dismiss(move || {
                    if let Some(scroll_view) = scroll_view.load() {
                        scroll_view.sheet_is_gone(number);
                    }
                });
            }
            (Some(SheetStep::GiveHeight { .. } | SheetStep::Dismiss) | None, _) => {}
        }
    }

    fn present_sheet(&self, height: f32) {
        let number = self.ivars().sheet.borrow().last_number + 1;
        let presenting = self.window().and_then(|window| window.rootViewController());
        let sheet = PlatformSheet::new(self, height, number);
        let (Some(presenting), Some(sheet)) = (presenting, sheet) else {
            self.note_happening("sheet not presented", "");
            let _ = self.ivars().sheet.borrow_mut().presence.gone();
            self.ivars().sheet.borrow_mut().dismissal_untold = true;
            self.tell_of_untold_sheet_dismissal();
            return;
        };
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.draw_sheet_in(sheet.view());
        }
        let sheet = Rc::new(sheet);
        let mut showing = self.ivars().sheet.borrow_mut();
        showing.sheet = Some(Rc::clone(&sheet));
        showing.last_number = number;
        drop(showing);
        sheet.present(&presenting);
    }

    fn leave_sheet_drawing(&self) {
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.leave_sheet();
        }
    }

    fn sheet_is_gone(&self, number: u64) {
        if !self.shows_sheet(number) {
            return;
        }
        let (gone, step) = {
            let mut showing = self.ivars().sheet.borrow_mut();
            (showing.sheet.take(), showing.presence.gone())
        };
        drop(gone);
        self.take_sheet_step(step);
    }
}
