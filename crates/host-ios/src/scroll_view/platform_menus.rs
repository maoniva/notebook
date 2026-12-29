use std::time::Instant;

use host_apple::{MainThreadWake, MenusToFollow, ScrollerHost};
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};

use super::HostScrollView;
use crate::frame_watcher::tell_frame_watcher;
use crate::menu_button::MenuButton;
use crate::menu_shape::{MenuButtonPlace, menu_button_place};

impl HostScrollView {
    pub(super) fn install_menu_button(&self) {
        let button = MenuButton::new(self, self.mtm());
        let _ = self.ivars().menu_button.set(button);
        let scroll_view = Weak::new(self);
        let next_menu_wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.open_next_menu();
            }
        });
        let _ = self.ivars().next_menu_wake.set(next_menu_wake);
    }

    pub(super) fn follow_menus(&self, menus: MenusToFollow) {
        if menus.closes_open
            && let Some(button) = self.ivars().menu_button.get()
        {
            button.close_menu();
        }
        if menus.opens_next
            && let Some(next_menu_wake) = self.ivars().next_menu_wake.get()
        {
            next_menu_wake.wake();
        }
    }

    fn open_next_menu(&self) {
        let Some(button) = self.ivars().menu_button.get() else {
            return;
        };
        let turned_to_menu = Instant::now();
        if self.places_button_for_next_menu(button)
            && let Some(menu) = self.with_host(ScrollerHost::take_menu_to_open).flatten()
        {
            if button.open(&menu) {
                let took = turned_to_menu.elapsed();
                tell_frame_watcher(|watcher| watcher.platform_menu_shown(took));
            } else {
                self.note_happening("menu not shown", &menu.label);
                self.with_host(ScrollerHost::menu_not_shown);
            }
        }
        self.wake_warm_up_step();
    }

    fn places_button_for_next_menu(&self, button: &MenuButton) -> bool {
        let next = || self.with_host(|host, _| host.next_menu_to_open()).flatten();
        let Some((id, anchor)) = next() else {
            return false;
        };
        match menu_button_place(anchor) {
            MenuButtonPlace::InAppArea(place) => {
                let Some(root) = self.superview() else {
                    return false;
                };
                button.place_on(&root, place);
            }
            MenuButtonPlace::InSheet(place) => {
                let Some(sheet) = self.sheet_view() else {
                    return false;
                };
                button.place_on(&sheet, place);
            }
        }
        next().is_some_and(|(still_next, _)| still_next == id)
    }

    /// Tells the app the platform's menu closed, with the item at the place `chosen` chosen, or none.
    pub fn platform_menu_closed(&self, chosen: Option<usize>) {
        if self
            .with_host(|host, now| host.menu_closed(chosen, now))
            .is_none()
        {
            eprintln!("notebook: the app was not told a menu closed: the host was busy");
        }
        self.wake_warm_up_step();
    }
}
