use geometry::{Insets, Size};
use host_contract::{App, EventOutcome, Frame, HostEventKind, HostState, SheetArea, Sheets};

use super::TestHost;

/// An on-screen keyboard over the platform sheet, as iOS raises one for a field of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyboardOverSheet {
    /// How much of the sheet area it covers, from the foot up, in pixels.
    pub covered_height: f32,
    /// How much taller than it was asked for the platform makes the sheet while the keyboard is up, in pixels.
    pub added_sheet_height: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SheetHeightAndKeyboard {
    height: f32,
    keyboard: Option<KeyboardOverSheet>,
}

impl<A: App> TestHost<A> {
    /// Dismisses the sheet that shows, as a person does by dragging it down: sends a state without it, and then
    /// tells the app.
    ///
    /// # Panics
    ///
    /// Panics if no sheet shows.
    pub fn dismiss_sheet(&mut self) -> EventOutcome {
        assert!(
            self.state.sheet.is_some(),
            "no sheet shows for the person to dismiss"
        );
        self.take_sheet_away();
        self.deliver_state();
        self.deliver(HostEventKind::SheetDismissed)
    }

    /// Raises `keyboard` over the sheet that shows, changes it, or takes it away, and sends the state with the sheet
    /// area it leaves. The keyboard belongs to the sheet, so the app area is told of none, also once the sheet is gone,
    /// until the test sends a state with one.
    ///
    /// # Panics
    ///
    /// Panics if no sheet shows.
    pub fn set_keyboard_over_sheet(&mut self, keyboard: Option<KeyboardOverSheet>) -> EventOutcome {
        assert!(
            self.state.sheet.is_some(),
            "no sheet shows for a keyboard to cover"
        );
        self.sheet_height_and_keyboard.keyboard = keyboard;
        self.state.area.keyboard = None;
        self.give_sheet_its_area();
        self.deliver_state()
    }

    pub(super) fn show_sheet(&mut self, height: f32) {
        assert_eq!(
            self.state.abilities.sheets,
            Sheets::Shown,
            "the app asked for a sheet of a host that shows none"
        );
        self.sheet_height_and_keyboard.height = height;
        self.give_sheet_its_area();
    }

    pub(super) fn take_sheet_away(&mut self) {
        self.state.sheet = None;
        self.slots_laid.count_slots_in_sheet_anew();
        self.sheet_height_and_keyboard = SheetHeightAndKeyboard::default();
    }

    fn give_sheet_its_area(&mut self) {
        let SheetHeightAndKeyboard { height, keyboard } = self.sheet_height_and_keyboard;
        let (covered_height, added_height) = keyboard.map_or((0.0, 0.0), |keyboard| {
            (keyboard.covered_height, keyboard.added_sheet_height)
        });
        self.state.sheet = Some(SheetArea {
            size: Size::new(self.state.area.size.width, height + added_height),
            covered: Insets::new(0.0, 0.0, covered_height, 0.0),
        });
    }
}

pub(super) fn check_sheet_drawn(frame: &Frame, state: &HostState) {
    let drawn = frame.sheet.as_ref().map(|sheet| sheet.size);
    let shown = state.sheet.map(|sheet| sheet.size);
    assert!(
        drawn.is_none() || drawn == shown,
        "the app drew a sheet of {drawn:?}, but the sheet that shows is {shown:?}"
    );
}
