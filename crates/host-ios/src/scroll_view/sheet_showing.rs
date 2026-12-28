use std::rc::Rc;

use host_apple::{ScrollerHost, SheetChange};
use objc2::DefinedClass;
use objc2::rc::Weak;

use super::HostScrollView;
use crate::platform_sheet::PlatformSheet;
use crate::sheet_presence::{SheetPresence, SheetStep};

/// The platform sheet that shows or still moves away, if any, with its number, and what the app asked of it since.
#[derive(Default)]
pub struct SheetShowing {
    presence: SheetPresence,
    sheet: Option<(u64, Rc<PlatformSheet>)>,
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

    fn drop_sheet(&self, number: u64) -> bool {
        let mut showing = self.ivars().sheet.borrow_mut();
        let dropped = showing.sheet.take_if(|(shown, _)| *shown == number);
        drop(showing);
        dropped.is_some()
    }

    fn take_sheet_step(&self, step: Option<SheetStep>) {
        let sheet = self.ivars().sheet.borrow().sheet.clone();
        match (step, sheet) {
            (Some(SheetStep::Present { height }), _) => self.present_sheet(height),
            (Some(SheetStep::GiveHeight { height }), Some((_, sheet))) => sheet.give_height(height),
            (Some(SheetStep::Dismiss), Some((number, sheet))) => {
                self.leave_sheet_drawing();
                let scroll_view = Weak::new(self);
                sheet.dismiss(move || {
                    if let Some(scroll_view) = scroll_view.load() {
                        scroll_view.closed_sheet_left(number);
                    }
                });
            }
            (Some(SheetStep::GiveHeight { .. } | SheetStep::Dismiss) | None, _) => {}
        }
    }

    fn present_sheet(&self, height: f32) {
        let number = self.ivars().sheet.borrow().presence.number();
        let presenting = self.window().and_then(|window| window.rootViewController());
        let sheet = PlatformSheet::new(self, height, number);
        let (Some(presenting), Some(sheet)) = (presenting, sheet) else {
            self.note_happening("sheet not presented", "");
            let _ = self.ivars().sheet.borrow_mut().presence.dismissed(number);
            self.tell_of_untold_sheet_dismissal();
            return;
        };
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.draw_sheet_in(sheet.view());
        }
        let sheet = Rc::new(sheet);
        self.ivars().sheet.borrow_mut().sheet = Some((number, Rc::clone(&sheet)));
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
