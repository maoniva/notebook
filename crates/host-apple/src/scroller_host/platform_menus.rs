use std::collections::{HashSet, VecDeque};

use host_contract::{
    App, EventOutcome, HostEventKind, HostTime, PlatformMenu, PointerEvent, PointerId,
    PointerPhase, RequestId, ServiceResult,
};

use super::ScrollerHost;

/// The menus the app asked the platform to show: those that wait, and the open one, with the presses that are down,
/// which an opening menu takes from the app.
#[derive(Debug, Default)]
pub(super) struct PlatformMenus {
    waiting: VecDeque<(RequestId, PlatformMenu)>,
    open: Option<RequestId>,
    close_open: bool,
    presses: Vec<PointerEvent>,
    releases_taken: HashSet<PointerId>,
}

impl PlatformMenus {
    pub(super) fn wait_to_open(&mut self, id: RequestId, menu: PlatformMenu) {
        self.waiting.push_back((id, menu));
    }

    /// Notes that the app closed the menu of `id`, and says whether that menu was still waiting to open, so that its
    /// request is answered now.
    pub(super) fn close(&mut self, id: RequestId) -> bool {
        self.close_open |= self.open == Some(id);
        let waiting_before = self.waiting.len();
        self.waiting.retain(|(waiting, _)| *waiting != id);
        self.waiting.len() < waiting_before
    }

    fn takes_release_of(&mut self, pointer: &PointerEvent) -> bool {
        match pointer.phase {
            PointerPhase::Down => {
                self.releases_taken.remove(&pointer.pointer);
                self.presses.push(*pointer);
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                self.presses
                    .retain(|press| press.pointer != pointer.pointer);
                return self.releases_taken.remove(&pointer.pointer);
            }
            _ => {}
        }
        false
    }
}

impl<A: App> ScrollerHost<A> {
    /// Sends the app a pointer's event, but for the end of a press a menu of the platform's took from it.
    pub fn send_pointer(&mut self, pointer: PointerEvent, now: HostTime) -> EventOutcome {
        if self.platform.menus.takes_release_of(&pointer) {
            return EventOutcome::Handled;
        }
        self.deliver(now, HostEventKind::Pointer(pointer))
    }

    /// Whether a menu waits to be opened with [`Self::take_menu_to_open`], which the caller calls from a turn of its
    /// main loop in which it holds nothing of the app's.
    pub fn wants_menu_opened(&self) -> bool {
        self.platform.menus.open.is_none() && !self.platform.menus.waiting.is_empty()
    }

    /// The next menu to open, or `None` when one is open or none waits. The presses that are down are cancelled, since
    /// the platform follows them into the menu. The caller opens it at once, and calls [`Self::menu_closed`] once it
    /// closed.
    pub fn take_menu_to_open(&mut self, now: HostTime) -> Option<PlatformMenu> {
        while self.platform.menus.open.is_none() {
            let (id, menu) = self.platform.menus.waiting.pop_front()?;
            self.platform.menus.open = Some(id);
            self.platform.menus.close_open = false;
            for press in std::mem::take(&mut self.platform.menus.presses) {
                self.platform.menus.releases_taken.insert(press.pointer);
                self.deliver(
                    now,
                    HostEventKind::Pointer(PointerEvent {
                        phase: PointerPhase::Cancel,
                        button: None,
                        ..press
                    }),
                );
            }
            if !self.take_open_menu_to_close() {
                return Some(menu);
            }
            self.menu_closed(None, now);
        }
        None
    }

    /// Whether the app closed the open menu since the last call, which the caller then closes.
    pub const fn take_open_menu_to_close(&mut self) -> bool {
        std::mem::replace(&mut self.platform.menus.close_open, false)
    }

    /// Tells the app the open menu closed, with the item at the place `chosen` among [`PlatformMenu::items`] chosen, or
    /// none.
    pub fn menu_closed(&mut self, chosen: Option<usize>, now: HostTime) {
        if let Some(id) = self.platform.menus.open.take() {
            let result = ServiceResult::MenuClosed { chosen };
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
