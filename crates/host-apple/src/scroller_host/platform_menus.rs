use host_contract::{
    App, EventOutcome, HostEventKind, HostTime, MenuAnchor, PlatformMenu, PointerEvent, RequestId,
    ServiceFailure, ServiceResult,
};

use super::ScrollerHost;

/// What the app's last calls left the caller to do about the platform's menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenusToFollow {
    /// Whether to close the open menu, which the app closed.
    pub closes_open: bool,
    /// Whether to open the next one with [`ScrollerHost::take_menu_to_open`], from a turn of the main loop in which the
    /// caller holds nothing of the app's.
    pub opens_next: bool,
}

/// How the menu [`ScrollerHost::take_menu_to_open`] gave ended, which the caller keeps until it has told the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEnd {
    /// It closed, with the item at the place `chosen` among [`PlatformMenu::items`] chosen, or none.
    Closed {
        /// The place of the chosen item.
        chosen: Option<usize>,
    },
    /// The platform could not show it.
    NotShown,
}

impl<A: App> ScrollerHost<A> {
    /// What is left to do about the menus since the last call.
    pub fn take_menus_to_follow(&mut self) -> MenusToFollow {
        MenusToFollow {
            closes_open: self.take_open_menu_to_close(),
            opens_next: self.wants_menu_opened(),
        }
    }

    /// Sends the app a pointer's event, but for the end of a press that a menu, an alert or a day picker of the
    /// platform's took from it.
    pub fn send_pointer(&mut self, pointer: PointerEvent, now: HostTime) -> EventOutcome {
        if self.platform.presses.follow_and_say_if_taken(&pointer) {
            return EventOutcome::Handled;
        }
        self.deliver(now, HostEventKind::Pointer(pointer))
    }

    /// Whether a menu waits to be opened with [`Self::take_menu_to_open`], which the caller calls from a turn of its
    /// main loop in which it holds nothing of the app's.
    pub fn wants_menu_opened(&self) -> bool {
        self.next_menu_to_open().is_some()
    }

    /// The menu [`Self::take_menu_to_open`] is to give next, by its request and where it opens from, or `None` when a
    /// menu, an alert or a day picker is open, or none waits. A caller that has to make ready for a menu does so before
    /// it takes it, since a menu the app closes while it still waits is answered and never given.
    pub fn next_menu_to_open(&self) -> Option<(RequestId, MenuAnchor)> {
        if self.platform.alerts.shown.open().is_some() || self.platform.day_pickers.open().is_some()
        {
            return None;
        }
        (self.platform.menus.next_to_open()).map(|(id, menu)| (*id, menu.anchor))
    }

    /// Takes the menu [`Self::next_menu_to_open`] says, which the caller opens at once, and calls [`Self::menu_closed`]
    /// once it closed. The presses that are down are cancelled, since the platform follows them into the menu. When the
    /// app closes the menu as they end, it is answered and `None` given, and one that waits behind it is left for
    /// another turn, which [`Self::take_menus_to_follow`] asks for.
    pub fn take_menu_to_open(&mut self, now: HostTime) -> Option<PlatformMenu> {
        self.next_menu_to_open()?;
        let menu = self.platform.menus.open_next()?;
        self.cancel_presses_that_are_down(now);
        if self.take_open_menu_to_close() {
            self.menu_closed(None, now);
            return None;
        }
        Some(menu)
    }

    /// Whether the app closed the open menu since the last call, which the caller then closes.
    pub fn take_open_menu_to_close(&mut self) -> bool {
        self.platform.menus.take_open_to_close()
    }

    /// Tells the app how the open menu ended.
    pub fn menu_ended(&mut self, end: MenuEnd, now: HostTime) {
        match end {
            MenuEnd::Closed { chosen } => self.menu_closed(chosen, now),
            MenuEnd::NotShown => self.menu_not_shown(now),
        }
    }

    /// Tells the app the open menu closed, with the item at the place `chosen` among [`PlatformMenu::items`] chosen, or
    /// none.
    pub fn menu_closed(&mut self, chosen: Option<usize>, now: HostTime) {
        self.answer_open_menu(ServiceResult::MenuClosed { chosen }, now);
    }

    /// Tells the app the platform could not show the menu [`Self::take_menu_to_open`] gave.
    pub fn menu_not_shown(&mut self, now: HostTime) {
        self.answer_open_menu(ServiceResult::Failed(ServiceFailure::Unavailable), now);
    }

    pub(super) fn cancel_presses_that_are_down(&mut self, now: HostTime) {
        for end in self.platform.presses.take_cancels_of_presses_down() {
            self.deliver(now, HostEventKind::Pointer(end));
        }
    }

    fn answer_open_menu(&mut self, result: ServiceResult, now: HostTime) {
        if let Some(id) = self.platform.menus.take_closed() {
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
