use std::cell::{Cell, OnceCell, RefCell};
use std::time::Instant;

use host_apple::{MainThreadWake, MenuEnd, MenusToFollow, ScrollerHost};
use host_contract::HeldRow;
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly};
use objc2_ui_kit::UIImage;

use super::HostScrollView;
use crate::frame_watcher::tell_frame_watcher;
use crate::menu_button::MenuButton;
use crate::menu_shape::{MenuButtonPlace, menu_button_place};

/// The button whose menu is open, if any, how the last menu ended and that a lifted row is back until the app was told,
/// and the wake whose turn of the main loop tells the app of those and opens the next one.
#[derive(Default)]
pub struct MenuShowing {
    button_of_open: RefCell<Option<Retained<MenuButton>>>,
    untold_end: Cell<Option<MenuEnd>>,
    row_back_is_untold: Cell<bool>,
    wake: OnceCell<MainThreadWake>,
}

impl HostScrollView {
    pub(super) fn install_next_menu_wake(&self) {
        let scroll_view = Weak::new(self);
        let next_menu_wake = MainThreadWake::new(self.mtm(), move || {
            if let Some(scroll_view) = scroll_view.load() {
                scroll_view.open_next_menu();
            }
        });
        let _ = self.ivars().menu.wake.set(next_menu_wake);
    }

    pub(super) fn follow_menus(&self, menus: MenusToFollow) {
        if menus.closes_open {
            self.close_open_menu();
        }
        if menus.opens_next {
            self.wake_for_menus();
        }
    }

    fn wake_for_menus(&self) {
        if let Some(next_menu_wake) = self.ivars().menu.wake.get() {
            next_menu_wake.wake();
        }
    }

    fn close_open_menu(&self) {
        if let Some(button) = self.button_of_open_menu() {
            button.close_menu();
        } else {
            self.close_menu_of_lifted_row();
        }
    }

    /// Closes the menu of the row the platform lifted, if one is open, so that the row goes back.
    pub fn close_menu_of_lifted_row(&self) {
        if let Some(lifting) = self.ivars().held_row_lifting.get()
            && lifting.menu_is_open()
        {
            lifting.close_menu();
        }
    }

    /// The row a finger rests on, with a picture of what the app draws for it, or `None` when the platform may lift no
    /// row or the graphics card gave no picture of it.
    pub fn held_row_with_its_picture(&self) -> Option<(HeldRow, Retained<UIImage>)> {
        let Ok(mut running) = self.ivars().running.try_borrow_mut() else {
            eprintln!("notebook: a held row was not looked for: the host was busy");
            return None;
        };
        let running = &mut *running;
        let host = running.host.as_ref()?;
        let row = host.held_row()?;
        match (running.drawing).picture_of_held_row(&row, host.state().area.scale) {
            Ok(image) => Some((row, image)),
            Err(reason) => {
                eprintln!("notebook: a held row was not lifted, with no picture of it: {reason}");
                None
            }
        }
    }

    pub(super) fn carry_lifted_row(&self) {
        let Some(lifting) = self.ivars().held_row_lifting.get() else {
            return;
        };
        let Some(row) = lifting.row_carried() else {
            return;
        };
        let Ok(running) = self.ivars().running.try_borrow() else {
            return;
        };
        let place = (running.host.as_ref()).and_then(|host| host.place_of_row(row));
        drop(running);
        lifting.carry_row_to(place);
    }

    pub(super) fn button_of_open_menu(&self) -> Option<Retained<MenuButton>> {
        self.ivars().menu.button_of_open.borrow().clone()
    }

    fn open_next_menu(&self) {
        self.tell_of_untold_menu_end_and_row_back();
        let turned_to_menu = Instant::now();
        let button = MenuButton::new(self, self.mtm());
        let menu = if self.place_button_and_say_if_same_menu_is_next(&button) {
            self.with_host(ScrollerHost::take_menu_to_open).flatten()
        } else {
            None
        };
        if let Some(menu) = menu {
            *self.ivars().menu.button_of_open.borrow_mut() = Some(button.clone());
            if button.open(&menu) {
                let took = turned_to_menu.elapsed();
                tell_frame_watcher(|watcher| watcher.platform_menu_shown(took));
            } else {
                self.ivars().menu.button_of_open.take();
                button.removeFromSuperview();
                self.note_happening("menu not shown", &menu.label);
                self.menu_ended(MenuEnd::NotShown);
            }
        } else {
            button.removeFromSuperview();
        }
        self.wake_warm_up_step();
    }

    fn place_button_and_say_if_same_menu_is_next(&self, button: &MenuButton) -> bool {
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
        self.ivars().menu.button_of_open.take();
        self.menu_ended(MenuEnd::Closed { chosen });
        self.wake_warm_up_step();
    }

    fn menu_ended(&self, end: MenuEnd) {
        self.ivars().menu.untold_end.set(Some(end));
        self.tell_of_ended_menu();
    }

    /// Tells the app nothing of the platform's shows the lifted row any more, from a later turn when the host is busy.
    pub fn lifted_row_is_back(&self) {
        self.ivars().menu.row_back_is_untold.set(true);
        self.tell_of_untold_menu_end_and_row_back();
    }

    /// Tells the app how the last menu ended and then that its row is back, where it was not told of them yet.
    pub fn tell_of_untold_menu_end_and_row_back(&self) {
        self.tell_of_ended_menu();
        let row_back_is_untold = &self.ivars().menu.row_back_is_untold;
        if row_back_is_untold.take() && self.with_host(ScrollerHost::lifted_row_back).is_none() {
            row_back_is_untold.set(true);
            self.wake_for_menus();
        }
    }

    fn tell_of_ended_menu(&self) {
        let Some(end) = self.ivars().menu.untold_end.take() else {
            return;
        };
        if self
            .with_host(|host, now| host.menu_ended(end, now))
            .is_none()
        {
            self.ivars().menu.untold_end.set(Some(end));
            self.wake_for_menus();
        }
    }
}
