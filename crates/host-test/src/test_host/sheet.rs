use geometry::{Insets, Size};
use host_contract::{App, EventOutcome, Frame, HostEventKind, HostState, SheetArea, Sheets};

use super::TestHost;

impl<A: App> TestHost<A> {
    /// Dismisses the sheet that shows, as a person does by dragging it down: sends a state without it, and then
    /// tells the app.
    ///
    /// # Panics
    ///
    /// Panics if no sheet shows.
    pub fn dismiss_sheet(&mut self) -> EventOutcome {
        assert!(
            self.state.sheet.take().is_some(),
            "no sheet shows for the person to dismiss"
        );
        self.deliver_state();
        self.deliver(HostEventKind::SheetDismissed)
    }

    pub(super) fn show_sheet(&mut self, height: f32) {
        assert_eq!(
            self.state.abilities.sheets,
            Sheets::Shown,
            "the app asked for a sheet of a host that shows none"
        );
        self.state.sheet = Some(SheetArea {
            size: Size::new(self.state.area.size.width, height),
            covered: Insets::ZERO,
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
