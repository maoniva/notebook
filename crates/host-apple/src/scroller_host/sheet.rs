use host_contract::{App, HostEvent, HostEventKind, HostTime, SheetArea};

use super::ScrollerHost;

/// What the app asked of the platform sheet, which the caller does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetChange {
    /// Show a sheet with this much height inside for the app, in points, or give the one that shows that height.
    Show {
        /// The height the app wants, without what the platform adds.
        height: f32,
    },
    /// Close the sheet, if one shows. The app has already been told it is gone.
    Close,
}

#[derive(Debug, Default)]
pub(super) struct SheetFollowing {
    change: Option<SheetChange>,
    app_wants_sheet: bool,
    closed_untold: bool,
    closed_but_still_there: Option<SheetArea>,
}

impl SheetFollowing {
    pub(super) const fn has_change(&self) -> bool {
        self.change.is_some()
    }

    pub(super) const fn show(&mut self, height: f32) {
        self.change = Some(SheetChange::Show { height });
        self.app_wants_sheet = true;
    }

    pub(super) const fn close(&mut self) {
        self.change = Some(SheetChange::Close);
        self.app_wants_sheet = false;
        self.closed_untold = true;
    }
}

impl<A: App> ScrollerHost<A> {
    /// What the app asked of the platform sheet since the last call, the last of several requests, which the caller
    /// does. An app that closed a sheet and asked for one before this call keeps the sheet it had, and has been told
    /// its area again.
    pub const fn take_sheet_change(&mut self) -> Option<SheetChange> {
        self.sheet.closed_but_still_there = None;
        self.sheet.change.take()
    }

    /// Tells the app the area of the sheet that shows, if that changed, but not of one it closed.
    pub fn set_sheet(&mut self, sheet: SheetArea, now: HostTime) {
        if !self.sheet.app_wants_sheet {
            if self.sheet.has_change() {
                self.sheet.closed_but_still_there = Some(sheet);
            }
        } else if self.state.sheet != Some(sheet) {
            self.state.sheet = Some(sheet);
            self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
        }
    }

    /// Tells the app the person dismissed the sheet, or that the platform could not show it: a state without it, if one
    /// showed, and then that it was dismissed. It tells nothing when the app wants no sheet, as when it closed it
    /// meanwhile.
    pub fn dismiss_sheet(&mut self, now: HostTime) {
        self.sheet.closed_but_still_there = None;
        if !std::mem::take(&mut self.sheet.app_wants_sheet) {
            return;
        }
        self.sheet.change = None;
        if self.state.sheet.take().is_some() {
            self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
        }
        self.deliver(now, HostEventKind::SheetDismissed);
    }

    pub(super) fn tell_of_sheet_closed_or_asked_for_again(&mut self, now: HostTime) {
        loop {
            let closed = std::mem::take(&mut self.sheet.closed_untold)
                .then(|| self.state.sheet.take())
                .flatten();
            if closed.is_some() {
                self.sheet.closed_but_still_there = closed;
            } else if self.sheet.app_wants_sheet
                && let Some(still_there) = self.sheet.closed_but_still_there.take()
            {
                self.state.sheet = Some(still_there);
            } else {
                return;
            }
            let kind = HostEventKind::StateChanged(self.state.clone());
            let _ = self.app.handle_event(HostEvent { time: now, kind });
            self.take_app_requests();
        }
    }
}
