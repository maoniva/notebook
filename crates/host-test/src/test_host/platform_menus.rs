use std::collections::{HashSet, VecDeque};

use host_contract::{
    App, EventOutcome, HostEventKind, Key, KeyEvent, KeyState, Menus, NamedKey, PlatformMenu,
    PlatformMenuItem, PointerEvent, PointerId, PointerPhase, RequestId, ServiceRequest,
    ServiceResult,
};

use super::TestHost;

/// The menus the app asked the platform to show and that have not closed, the open one first, with the presses that
/// are down, which an opening menu takes from the app.
#[derive(Debug, Default)]
pub(super) struct PlatformMenus {
    asked_for: VecDeque<(RequestId, PlatformMenu)>,
    opened: Option<RequestId>,
    to_close: Vec<RequestId>,
    presses: Vec<PointerEvent>,
    releases_taken: HashSet<PointerId>,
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

    fn follow_presses(&mut self, pointer: &PointerEvent) {
        let begins_or_ends_a_press = matches!(
            pointer.phase,
            PointerPhase::Down | PointerPhase::Up | PointerPhase::Cancel
        );
        if !begins_or_ends_a_press {
            return;
        }
        self.presses
            .retain(|press| press.pointer != pointer.pointer);
        if pointer.phase == PointerPhase::Down {
            self.presses.push(*pointer);
        }
    }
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
            assert_eq!(
                self.state.abilities.menus,
                Menus::Platform,
                "the app asked a host that shows no menus for one"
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
        for press in std::mem::take(&mut self.platform_menus.presses) {
            self.platform_menus.releases_taken.insert(press.pointer);
            self.deliver(HostEventKind::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                button: None,
                ..press
            }));
        }
    }

    pub(super) fn platform_menu_takes_pointer(&mut self, pointer: &PointerEvent) -> bool {
        let menus = &mut self.platform_menus;
        let is_release = matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel);
        if is_release && menus.releases_taken.remove(&pointer.pointer) {
            return true;
        }
        if menus.asked_for.is_empty() {
            menus.follow_presses(pointer);
            return false;
        }
        if pointer.phase == PointerPhase::Down {
            menus.releases_taken.insert(pointer.pointer);
            self.close_platform_menu();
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

    pub(super) fn show_edit_menu(&mut self) {
        assert!(
            matches!(
                self.state.abilities.edit_menu,
                host_contract::EditMenu::OnRequest(_)
            ),
            "the app asked for the platform's edit menu of a host that has none"
        );
        self.edit_menus_shown += 1;
    }
}
