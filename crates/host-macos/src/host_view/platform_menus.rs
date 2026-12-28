use host_apple::{MainThreadWake, ScrollerHost};
use host_contract::MenuAnchor;
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSAppearanceCustomization, NSMenu, NSMenuItem};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::HostContentView;
use crate::MenuByControl;
use crate::application::stop_application;
use crate::platform_menu::new_platform_menu;

/// The menu of `AppKit`'s that is open, the item chosen in it, and what opens the next one from the main run loop, in a
/// turn of its own.
#[derive(Debug, Default)]
pub struct OpenMenu {
    open_next: Option<MainThreadWake>,
    menu: Option<Retained<NSMenu>>,
    chosen: Option<usize>,
}

/// What the app's last call left to do about its menus.
#[derive(Clone, Copy, Debug)]
pub struct MenusToFollow {
    pub closes_open: bool,
    pub opens_next: bool,
}

impl HostContentView {
    pub(super) fn open_menus_from_the_run_loop(&self) {
        let content_view = Weak::new(self);
        let open_next = MainThreadWake::new(self.mtm(), move || {
            if let Some(content_view) = content_view.load() {
                content_view.open_next_menu();
            }
        });
        self.ivars().following.borrow_mut().open_menu.open_next = Some(open_next);
    }

    pub(super) fn follow_menus(&self, menus: MenusToFollow) {
        if menus.closes_open {
            self.close_open_menu();
        }
        let open_next = self.ivars().following.borrow().open_menu.open_next;
        if menus.opens_next
            && let Some(open_next) = open_next
        {
            open_next.wake();
        }
    }

    pub(super) fn close_open_menu(&self) {
        let menu = self.ivars().following.borrow().open_menu.menu.clone();
        if let Some(menu) = menu {
            menu.cancelTracking();
        }
    }

    pub(super) fn choose_platform_menu_item(&self, item: &NSMenuItem) {
        self.ivars().following.borrow_mut().open_menu.chosen = usize::try_from(item.tag()).ok();
    }

    fn open_next_menu(&self) {
        let Some(described) = self.with_host(ScrollerHost::take_menu_to_open).flatten() else {
            self.go_on_warming_up();
            return;
        };
        // SAFETY: the content view is borrowed until the menu has closed and is let go.
        let menu = unsafe { new_platform_menu(self.mtm(), &described, self) };
        menu.setAppearance(Some(&self.effectiveAppearance()));
        self.ivars().following.borrow_mut().open_menu.menu = Some(menu.clone());
        let top_left = self.menu_top_left(&menu, described.anchor);
        if let Some(top_left) = top_left {
            menu.popUpMenuPositioningItem_atLocation_inView(None, top_left, None);
        }
        let chosen = {
            let mut following = self.ivars().following.borrow_mut();
            following.open_menu.menu = None;
            following.open_menu.chosen.take()
        };
        let told = self.with_host(|host, now| match top_left {
            Some(_) => host.menu_closed(chosen, now),
            None => host.menu_not_shown(now),
        });
        if told.is_none() {
            eprintln!("notebook: the app was not told a menu closed: the window was busy");
        }
        self.go_on_warming_up();
        if self.has_ended() {
            stop_application(self.mtm());
        }
    }

    fn go_on_warming_up(&self) {
        if let Some(warm_up_step) = self.ivars().warm_up_step.get() {
            warm_up_step.wake();
        }
    }

    fn menu_top_left(&self, menu: &NSMenu, anchor: MenuAnchor) -> Option<NSPoint> {
        let window = self.window()?;
        let screen = window.screen()?.visibleFrame();
        let on_the_screen =
            |area: NSRect| window.convertRectToScreen(self.convertRect_toView(area, None));
        match anchor {
            MenuAnchor::Point(point) => {
                let point = NSPoint::new(f64::from(point.x), f64::from(point.y));
                Some(on_the_screen(NSRect::new(point, NSSize::ZERO)).origin)
            }
            MenuAnchor::Control { rect: control, gap } => {
                let control = on_the_screen(NSRect::new(
                    NSPoint::new(f64::from(control.origin.x), f64::from(control.origin.y)),
                    NSSize::new(
                        f64::from(control.size.width),
                        f64::from(control.size.height),
                    ),
                ));
                let placed = MenuByControl {
                    control_top: control.origin.y + control.size.height,
                    control_foot: control.origin.y,
                    gap: f64::from(gap),
                    menu_height: menu.size().height,
                    screen_foot: screen.origin.y,
                    screen_top: screen.origin.y + screen.size.height,
                };
                Some(NSPoint::new(control.origin.x, placed.menu_top()))
            }
        }
    }
}
