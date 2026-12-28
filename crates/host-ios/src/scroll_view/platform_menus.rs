use host_apple::{MainThreadWake, MenusToFollow, ScrollerHost};
use host_contract::MenuAnchor;
use objc2::rc::Weak;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_ui_kit::UIView;

use super::HostScrollView;
use crate::menu_button::MenuButton;

impl HostScrollView {
    pub(super) fn install_menu_button(&self, root: &UIView) {
        let button = MenuButton::on(root, self, self.mtm());
        let _ = self.ivars().menu_button.set(button);
        let scroll_view = Weak::new(self);
        let open_next = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.open_next_menu();
            }
        });
        let _ = self.ivars().next_menu_wake.set(open_next);
    }

    pub(super) fn follow_menus(&self, menus: MenusToFollow) {
        if menus.closes_open
            && let Some(button) = self.ivars().menu_button.get()
        {
            button.close_menu();
        }
        if menus.opens_next
            && let Some(open_next) = self.ivars().next_menu_wake.get()
        {
            open_next.wake();
        }
    }

    fn open_next_menu(&self) {
        let Some(button) = self.ivars().menu_button.get() else {
            return;
        };
        self.place_for_next_menu(button);
        if let Some(menu) = self.with_host(ScrollerHost::take_menu_to_open).flatten()
            && !button.open(&menu)
        {
            self.note_happening("menu not shown", &menu.label);
            self.with_host(ScrollerHost::menu_not_shown);
        }
        self.wake_warm_up_step();
    }

    fn place_for_next_menu(&self, button: &MenuButton) {
        let mut placed = None;
        while let next @ Some(anchor) = self.next_menu_anchor()
            && next != placed
        {
            button.place(anchor);
            placed = next;
        }
    }

    fn next_menu_anchor(&self) -> Option<MenuAnchor> {
        self.with_host(|host, _| host.next_menu_anchor()).flatten()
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
