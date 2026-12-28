use host_contract::{App, HostEvent, HostEventKind, HostTime, SheetArea};

use super::ScrollerHost;
use super::keyboard::SheetUnderKeyboard;

/// What the app asked of the platform sheet, which the caller does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SheetChange {
    /// Show a sheet with this much height inside for the app, in points, or give the one that shows that height.
    Show {
        /// The height the app wants, without what the platform adds.
        height: f32,
        /// Whether the app closed its sheet after the last change handed over, and then asked for this one.
        after_a_close: bool,
    },
    /// Close the sheet, if one shows. The app has already been told it is gone.
    Close,
}

#[derive(Debug, Default)]
pub(super) struct SheetFollowing {
    change: Option<SheetChange>,
    app_wants_sheet: bool,
    closed_untold: bool,
    pub(super) laid_out: Option<SheetUnderKeyboard>,
    closed_but_still_there: Option<SheetUnderKeyboard>,
    close_not_handed_over: bool,
}

impl SheetFollowing {
    pub(super) const fn has_change(&self) -> bool {
        self.change.is_some()
    }

    pub(super) const fn show(&mut self, height: f32) {
        self.change = Some(SheetChange::Show {
            height,
            after_a_close: self.close_not_handed_over,
        });
        self.app_wants_sheet = true;
    }

    pub(super) const fn close(&mut self) {
        self.change = Some(SheetChange::Close);
        self.app_wants_sheet = false;
        self.closed_untold = true;
        self.close_not_handed_over = true;
    }

    const fn close_is_yet_to_be_handed_over(&self) -> bool {
        !self.app_wants_sheet && self.has_change()
    }
}

impl<A: App> ScrollerHost<A> {
    /// What the app asked of the platform sheet since the last call, the last of several requests, which the caller
    /// does. An app that closed a sheet and asked for one before this call keeps the sheet it had, and has been told
    /// its area again.
    pub const fn take_sheet_change(&mut self) -> Option<SheetChange> {
        self.sheet.closed_but_still_there = None;
        self.sheet.close_not_handed_over = false;
        self.sheet.change.take()
    }

    /// Tells the app the area of the sheet that shows, with no keyboard over it, if that changed and the app wants a
    /// sheet. The area of one it closed is kept while the close is yet to be handed over, and told once the app asks for
    /// a sheet again.
    pub fn set_sheet(&mut self, sheet: SheetArea, now: HostTime) {
        self.set_sheet_under_keyboard(sheet, 0.0, now);
    }

    /// Does as [`Self::set_sheet`] for a sheet of which an on-screen keyboard covers the lowest `keyboard_covers` points.
    /// `sheet` says what else covers it. The keyboard counts as covering it only while it belongs to the sheet, for text
    /// input that started there.
    pub fn set_sheet_under_keyboard(
        &mut self,
        sheet: SheetArea,
        keyboard_covers: f32,
        now: HostTime,
    ) {
        let laid_out = SheetUnderKeyboard {
            area: sheet,
            keyboard_covers,
        };
        if self.sheet.close_is_yet_to_be_handed_over() {
            self.sheet.closed_but_still_there = Some(laid_out);
        } else if self.sheet.app_wants_sheet {
            self.sheet.laid_out = Some(laid_out);
            let told = laid_out.as_told(self.text_input.started_in_sheet());
            if self.state.sheet != Some(told) {
                self.state.sheet = Some(told);
                self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
            }
        }
    }

    /// Tells the app the person dismissed the sheet, or that the platform could not show it: a state without it, if one
    /// showed, and then that it was dismissed. It tells nothing when the app wants no sheet, as when it closed it
    /// meanwhile. When it closed it and asked for one again before the close was handed over, it is told only that the
    /// sheet is gone, and the one it asked for is still handed over.
    pub fn dismiss_sheet(&mut self, now: HostTime) {
        self.sheet.closed_but_still_there = None;
        if !self.sheet.app_wants_sheet {
            return;
        }
        let next_was_asked_for = self.sheet.close_not_handed_over;
        if !next_was_asked_for {
            self.sheet.app_wants_sheet = false;
            self.sheet.change = None;
        }
        self.tell_that_the_sheet_is_gone(now);
        if !next_was_asked_for {
            self.deliver(now, HostEventKind::SheetDismissed);
        }
    }

    /// Tells the app that the sheet it had is gone, if it still has one, as the caller presents the next. An app that
    /// closed a sheet and asked for one again before the close was handed over still has the one it closed, which the
    /// person may have dismissed meanwhile. It is told the next one's area by [`Self::set_sheet`].
    pub fn next_sheet_is_presented(&mut self, now: HostTime) {
        self.tell_that_the_sheet_is_gone(now);
    }

    fn tell_that_the_sheet_is_gone(&mut self, now: HostTime) {
        if self.take_sheet_and_forget_its_slots().is_some() {
            self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
        }
    }

    fn take_sheet_and_forget_its_slots(&mut self) -> Option<SheetArea> {
        self.slots.forget_sheet();
        self.state.sheet.take()
    }

    pub(super) fn tell_of_sheet_closed_or_asked_for_again(&mut self, now: HostTime) {
        loop {
            let closed = std::mem::take(&mut self.sheet.closed_untold)
                .then(|| self.take_sheet_and_forget_its_slots())
                .flatten();
            if closed.is_some() {
                self.sheet.closed_but_still_there = self.sheet.laid_out;
            } else if self.sheet.app_wants_sheet
                && let Some(still_there) = self.sheet.closed_but_still_there.take()
            {
                self.sheet.laid_out = Some(still_there);
                self.state.sheet = Some(still_there.as_told(self.text_input.started_in_sheet()));
            } else {
                return;
            }
            let kind = HostEventKind::StateChanged(self.state.clone());
            let _ = self.app.handle_event(HostEvent { time: now, kind });
            self.take_app_requests();
        }
    }
}
