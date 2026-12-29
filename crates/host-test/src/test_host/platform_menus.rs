use std::collections::VecDeque;

use host_contract::{
    App, EventOutcome, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PlatformMenu,
    PlatformMenuEntry, PlatformMenuItem, PointerEvent, PointerPhase, RequestId, ServiceRequest,
    ServiceResult,
};
use host_shared::PressesUnderMenus;

use super::TestHost;

#[derive(Debug, Default)]
pub(super) struct PlatformMenus {
    asked_for: VecDeque<(RequestId, PlatformMenu)>,
    opened: Option<RequestId>,
    to_close: Vec<RequestId>,
    presses: PressesUnderMenus,
}

impl PlatformMenus {
    pub(super) fn forget(&mut self, id: RequestId) {
        self.asked_for.retain(|(asked, _)| *asked != id);
    }

    fn next_to_open(&self) -> Option<RequestId> {
        self.asked_for
            .front()
            .map(|(id, _)| *id)
            .filter(|id| self.opened != Some(*id))
    }
}

fn holds_button_row(entries: &[PlatformMenuEntry]) -> bool {
    entries.iter().any(|entry| match entry {
        PlatformMenuEntry::ButtonRow(_) => true,
        PlatformMenuEntry::Submenu { entries, .. } => holds_button_row(entries),
        PlatformMenuEntry::Item(_) | PlatformMenuEntry::Separator => false,
    })
}

impl<A: App> TestHost<A> {
    /// The menu of the platform's that is open, or `None`.
    #[must_use]
    pub fn platform_menu(&self) -> Option<&PlatformMenu> {
        self.platform_menus.asked_for.front().map(|(_, menu)| menu)
    }

    /// Chooses the item at `place` of the open menu of the platform's, counted as [`PlatformMenu::items`] does, which
    /// closes it.
    ///
    /// # Panics
    ///
    /// Panics if no menu is open, or it has no such item or one that cannot be chosen, which no person could choose.
    pub fn choose_platform_menu_item(&mut self, place: usize) -> EventOutcome {
        let menu = self
            .platform_menu()
            .expect("a menu of the platform's is open");
        let can_be_chosen = menu
            .items()
            .get(place)
            .map(|item: &&PlatformMenuItem| item.enabled);
        assert_eq!(
            can_be_chosen,
            Some(true),
            "item {place} of the menu \"{}\" can be chosen",
            menu.label
        );
        self.answer_open_menu(Some(place))
    }

    /// Closes the open menu of the platform's with nothing chosen, as a press outside it or Escape does.
    ///
    /// # Panics
    ///
    /// Panics if no menu is open.
    pub fn close_platform_menu(&mut self) -> EventOutcome {
        self.answer_open_menu(None)
    }

    fn answer_open_menu(&mut self, chosen: Option<usize>) -> EventOutcome {
        let (id, _) = self
            .platform_menus
            .asked_for
            .front()
            .expect("a menu of the platform's is open");
        self.answer_service(*id, ServiceResult::MenuClosed { chosen })
    }

    pub(super) fn keep_platform_menu(&mut self, id: RequestId, service: &ServiceRequest) {
        if let ServiceRequest::ShowMenu(menu) = service {
            let menus = self.state.abilities.menus;
            assert!(
                menus.are_the_platforms(),
                "the app asked a host that shows no menus for one"
            );
            assert!(
                menus.have_button_rows() || !holds_button_row(&menu.entries),
                "the app asked a host that shows no rows of buttons for one"
            );
            self.platform_menus.asked_for.push_back((id, menu.clone()));
        }
    }

    pub(super) fn keep_platform_menu_to_close(&mut self, id: RequestId) {
        assert!(
            self.used_request_ids.contains(&id),
            "the app closed the menu of {id:?}, which it never asked for"
        );
        self.platform_menus.to_close.push(id);
    }

    pub(super) fn close_and_open_platform_menus(&mut self) {
        loop {
            if let Some(id) = self.platform_menus.to_close.pop() {
                if self.unanswered_request_ids.contains(&id) {
                    self.answer_service(id, ServiceResult::MenuClosed { chosen: None });
                }
            } else if let Some(id) = self.platform_menus.next_to_open() {
                self.platform_menus.opened = Some(id);
                self.cancel_presses_the_menu_takes();
            } else {
                return;
            }
        }
    }

    fn cancel_presses_the_menu_takes(&mut self) {
        self.forget_finger_on_a_row();
        for end in self.platform_menus.presses.taken_by_opening_menu() {
            self.deliver(HostEventKind::Pointer(end));
        }
    }

    pub(super) fn platform_menu_takes_pointer(&mut self, pointer: &PointerEvent) -> bool {
        let menus = &mut self.platform_menus;
        if menus.asked_for.is_empty() {
            return menus.presses.follow_and_say_if_taken(pointer);
        }
        if pointer.phase == PointerPhase::Down {
            menus.presses.take_press(pointer.pointer);
            self.close_platform_menu();
        } else {
            menus.presses.follow_and_say_if_taken(pointer);
        }
        true
    }

    pub(super) fn platform_menu_takes_key(&mut self, key: &KeyEvent) -> bool {
        if self.platform_menu().is_none() {
            return false;
        }
        if key.state == KeyState::Released {
            self.pressed_keys.remove(&key.key);
        } else if key.key == Key::Named(NamedKey::Escape) {
            self.close_platform_menu();
        }
        true
    }
}
