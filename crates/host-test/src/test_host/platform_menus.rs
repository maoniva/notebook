use host_contract::{
    App, EventOutcome, Key, KeyEvent, KeyState, NamedKey, PlatformMenu, PlatformMenuEntry,
    PlatformMenuItem, RequestId, ServiceRequest, ServiceResult,
};

use super::TestHost;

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
        self.platform_menus.now_open().map(|(_, menu)| menu)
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
            .now_open()
            .expect("a menu of the platform's is open");
        self.answer_service(id, ServiceResult::MenuClosed { chosen })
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
            self.platform_menus.keep(id, menu.clone());
        }
    }

    pub(super) fn keep_platform_menu_to_close(&mut self, id: RequestId) {
        assert!(
            self.used_request_ids.contains(&id),
            "the app closed the menu of {id:?}, which it never asked for"
        );
        self.platform_menus.keep_to_close(id);
    }

    pub(super) fn close_and_open_platform_menus(&mut self) {
        loop {
            if let Some(id) = self.platform_menus.next_to_close() {
                if self.unanswered_request_ids.contains(&id) {
                    self.answer_service(id, ServiceResult::MenuClosed { chosen: None });
                }
            } else if self.platform_alert().is_none()
                && self.platform_day_picker().is_none()
                && self.platform_menus.open_next()
            {
                self.cancel_presses_that_are_down();
            } else {
                return;
            }
        }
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
