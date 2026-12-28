use geometry::Rect;
use host_contract::{App, EventOutcome, HostEventKind, HostTime, SheetArea};

use super::ScrollerHost;

#[derive(Debug, Default)]
pub(super) struct KeyboardFollowing {
    over_app_area: Option<Rect>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct SheetUnderKeyboard {
    pub(super) area: SheetArea,
    pub(super) keyboard_covers: f32,
}

impl SheetUnderKeyboard {
    pub(super) const fn as_told(self, keyboard_is_the_sheets: bool) -> SheetArea {
        let mut told = self.area;
        if keyboard_is_the_sheets {
            told.covered.bottom = told.covered.bottom.max(self.keyboard_covers);
        }
        told
    }
}

impl<A: App> ScrollerHost<A> {
    /// Follows the part of the app area an on-screen keyboard covers, or that none does, and tells the app if that
    /// changed. A keyboard raised for text in the sheet belongs to the sheet: the app is told of it in the sheet area
    /// alone, by [`Self::set_sheet_under_keyboard`], and of none in the app area.
    pub fn set_keyboard(&mut self, keyboard: Option<Rect>, now: HostTime) -> EventOutcome {
        self.keyboard.over_app_area = keyboard;
        self.tell_of_keyboard_where_text_input_lies(now)
    }

    /// Tells the app of the on-screen keyboard in the area it belongs to, if it has not been told of it there: the one
    /// where text input last started. The caller asks once it has taken the requests of text input
    /// ([`Self::take_text_input_requests`]), which may have moved the text input from one area to the other while the
    /// keyboard stayed up.
    pub fn tell_of_keyboard_where_text_input_lies(&mut self, now: HostTime) -> EventOutcome {
        let is_the_sheets = self.text_input.started_in_sheet();
        let over_app_area = (self.keyboard.over_app_area).filter(|_| !is_the_sheets);
        let sheet = self.state.sheet.map(|told| {
            (self.sheet.laid_out).map_or(told, |laid_out| laid_out.as_told(is_the_sheets))
        });
        if self.state.area.keyboard == over_app_area && self.state.sheet == sheet {
            return EventOutcome::Ignored;
        }
        self.state.area.keyboard = over_app_area;
        self.state.sheet = sheet;
        self.deliver(now, HostEventKind::StateChanged(self.state.clone()))
    }
}
