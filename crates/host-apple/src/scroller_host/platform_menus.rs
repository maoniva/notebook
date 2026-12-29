use std::collections::VecDeque;

use host_contract::{
    App, EventOutcome, HostEventKind, HostTime, MenuAnchor, PlatformMenu, PointerEvent, RequestId,
    ServiceFailure, ServiceResult,
};
use host_shared::PressesUnderMenusAndAlerts;

use super::ScrollerHost;

#[derive(Debug, Default)]
pub(super) struct PlatformMenus {
    waiting: VecDeque<(RequestId, PlatformMenu)>,
    open: Option<RequestId>,
    close_open: bool,
    presses: PressesUnderMenusAndAlerts,
}

impl PlatformMenus {
    pub(super) fn wait_to_open(&mut self, id: RequestId, menu: PlatformMenu) {
        self.waiting.push_back((id, menu));
    }

    pub(super) fn close_and_say_if_it_still_waited(&mut self, id: RequestId) -> bool {
        self.close_open |= self.open == Some(id);
        let waiting_before = self.waiting.len();
        self.waiting.retain(|(waiting, _)| *waiting != id);
        self.waiting.len() < waiting_before
    }
}

/// What the app's last calls left the caller to do about the platform's menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenusToFollow {
    /// Whether to close the open menu, which the app closed.
    pub closes_open: bool,
    /// Whether to open the next one with [`ScrollerHost::take_menu_to_open`], from a turn of the main loop in which the
    /// caller holds nothing of the app's.
    pub opens_next: bool,
}

impl<A: App> ScrollerHost<A> {
    /// What is left to do about the menus since the last call.
    pub fn take_menus_to_follow(&mut self) -> MenusToFollow {
        MenusToFollow {
            closes_open: self.take_open_menu_to_close(),
            opens_next: self.wants_menu_opened(),
        }
    }

    /// Sends the app a pointer's event, but for the end of a press a menu of the platform's took from it.
    pub fn send_pointer(&mut self, pointer: PointerEvent, now: HostTime) -> EventOutcome {
        if self
            .platform
            .menus
            .presses
            .follow_and_say_if_taken(&pointer)
        {
            return EventOutcome::Handled;
        }
        self.deliver(now, HostEventKind::Pointer(pointer))
    }

    /// Whether a menu waits to be opened with [`Self::take_menu_to_open`], which the caller calls from a turn of its
    /// main loop in which it holds nothing of the app's.
    pub fn wants_menu_opened(&self) -> bool {
        self.next_menu_to_open().is_some()
    }

    /// The menu [`Self::take_menu_to_open`] is to give next, by its request and where it opens from, or `None` when one is
    /// open or none waits. A caller that has to make ready for a menu does so before it takes it, since a menu the app
    /// closes while it still waits is answered and never given.
    pub fn next_menu_to_open(&self) -> Option<(RequestId, MenuAnchor)> {
        let menus = &self.platform.menus;
        if menus.open.is_some() {
            return None;
        }
        (menus.waiting.front()).map(|(id, menu)| (*id, menu.anchor))
    }

    /// Takes the menu [`Self::next_menu_to_open`] says, which the caller opens at once, and calls [`Self::menu_closed`]
    /// once it closed. The presses that are down are cancelled, since the platform follows them into the menu. When the
    /// app closes the menu as they end, it is answered and `None` given, and one that waits behind it is left for
    /// another turn, which [`Self::take_menus_to_follow`] asks for.
    pub fn take_menu_to_open(&mut self, now: HostTime) -> Option<PlatformMenu> {
        if self.platform.menus.open.is_some() {
            return None;
        }
        let (id, menu) = self.platform.menus.waiting.pop_front()?;
        self.platform.menus.open = Some(id);
        self.platform.menus.close_open = false;
        for end in self.platform.menus.presses.taken_as_one_opens() {
            self.deliver(now, HostEventKind::Pointer(end));
        }
        if self.take_open_menu_to_close() {
            self.menu_closed(None, now);
            return None;
        }
        Some(menu)
    }

    /// Whether the app closed the open menu since the last call, which the caller then closes.
    pub const fn take_open_menu_to_close(&mut self) -> bool {
        std::mem::replace(&mut self.platform.menus.close_open, false)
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

    /// Whether a menu waits to open or is open.
    pub fn has_platform_menu(&self) -> bool {
        self.platform.menus.open.is_some() || !self.platform.menus.waiting.is_empty()
    }

    fn answer_open_menu(&mut self, result: ServiceResult, now: HostTime) {
        if let Some(id) = self.platform.menus.open.take() {
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
