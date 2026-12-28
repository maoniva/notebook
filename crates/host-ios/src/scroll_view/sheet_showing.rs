use host_apple::{ScrollerHost, SheetChange};
use objc2::DefinedClass;
use objc2::rc::Weak;

use super::HostScrollView;
use crate::platform_sheet::PlatformSheet;
use crate::sheet_steps::{SheetStep, SheetSteps};

/// The platform sheet that shows or still moves away, if any, and what the app asked of it since.
#[derive(Default)]
pub struct SheetShowing {
    steps: SheetSteps,
    sheet: Option<PlatformSheet>,
}

impl HostScrollView {
    pub(super) fn change_sheet(&self, change: SheetChange) {
        self.note_happening("sheet asked", &format!("{change:?}"));
        let step = self.ivars().sheet.borrow_mut().steps.asked(change);
        self.take_sheet_step(step);
    }

    /// Notes that the person dragged the sheet away, and tells the app.
    pub fn person_dismissed_sheet(&self) {
        self.note_happening("sheet dismissed", "");
        self.leave_sheet_drawing();
        self.sheet_is_gone();
        let _ = self.with_host(ScrollerHost::dismiss_sheet);
    }

    fn take_sheet_step(&self, step: Option<SheetStep>) {
        match step {
            Some(SheetStep::Present { height }) => self.present_sheet(height),
            Some(SheetStep::GiveHeight { height }) => {
                if let Some(sheet) = &self.ivars().sheet.borrow().sheet {
                    sheet.give_height(height);
                }
            }
            Some(SheetStep::Dismiss) => {
                self.leave_sheet_drawing();
                let scroll_view = Weak::new(self);
                if let Some(sheet) = &self.ivars().sheet.borrow().sheet {
                    sheet.dismiss(move || {
                        if let Some(scroll_view) = scroll_view.load() {
                            scroll_view.sheet_is_gone();
                        }
                    });
                }
            }
            None => {}
        }
    }

    fn present_sheet(&self, height: f32) {
        let presenting = self.window().and_then(|window| window.rootViewController());
        let (Some(presenting), Some(sheet)) = (presenting, PlatformSheet::new(self, height)) else {
            self.note_happening("sheet not presented", "");
            return;
        };
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.draw_sheet_in(sheet.view());
        }
        sheet.present(&presenting);
        self.ivars().sheet.borrow_mut().sheet = Some(sheet);
    }

    fn leave_sheet_drawing(&self) {
        if let Ok(mut running) = self.ivars().running.try_borrow_mut() {
            running.drawing.leave_sheet();
        }
    }

    fn sheet_is_gone(&self) {
        let (gone, step) = {
            let mut showing = self.ivars().sheet.borrow_mut();
            (showing.sheet.take(), showing.steps.gone())
        };
        drop(gone);
        self.take_sheet_step(step);
    }
}
