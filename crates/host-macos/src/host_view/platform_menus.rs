use host_apple::{MainThreadWake, ScrollerHost};
use host_contract::MenuAnchor;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::{NSAppearanceCustomization, NSMenu, NSMenuItem};
use objc2_foundation::{NSPoint, NSRect, NSSize};

use super::HostContentView;
use crate::MenuByControl;
use crate::platform_menu::new_platform_menu;

/// The menu of `AppKit`'s that is open, the item chosen in it, and what opens the next one from the main run loop, in a
/// turn of its own.
#[derive(Debug, Default)]
pub struct OpenMenu {
    open_next: Option<MainThreadWake>,
    menu: Option<Retained<NSMenu>>,
    chosen: Option<usize>,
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

    pub(super) fn follow_menus(&self, (closes, opens): (bool, bool)) {
        if closes {
            self.close_open_menu();
        }
        let open_next = self.ivars().following.borrow().open_menu.open_next;
        if opens && let Some(open_next) = open_next {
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
            return;
        };
        let target: &AnyObject = self.as_ref();
        // SAFETY: the content view answers `platformMenuItemChosen:` with the item as its one argument on the main
        // thread, and is borrowed until the menu has closed.
        let menu = unsafe { new_platform_menu(self.mtm(), &described, target) };
        menu.setAppearance(Some(&self.effectiveAppearance()));
        self.ivars().following.borrow_mut().open_menu.menu = Some(menu.clone());
        if let Some(top_left) = self.menu_top_left(&menu, described.anchor) {
            menu.popUpMenuPositioningItem_atLocation_inView(None, top_left, None);
        }
        let chosen = {
            let mut following = self.ivars().following.borrow_mut();
            following.open_menu.menu = None;
            following.open_menu.chosen.take()
        };
        self.with_host(|host, now| host.menu_closed(chosen, now));
    }

    fn menu_top_left(&self, menu: &NSMenu, anchor: MenuAnchor) -> Option<NSPoint> {
        let window = self.window()?;
        let on_the_screen =
            |area: NSRect| window.convertRectToScreen(self.convertRect_toView(area, None));
        match anchor {
            MenuAnchor::Point(point) => {
                let point = NSPoint::new(f64::from(point.x), f64::from(point.y));
                Some(on_the_screen(NSRect::new(point, NSSize::ZERO)).origin)
            }
            MenuAnchor::Control(control) => {
                let control = on_the_screen(NSRect::new(
                    NSPoint::new(f64::from(control.origin.x), f64::from(control.origin.y)),
                    NSSize::new(
                        f64::from(control.size.width),
                        f64::from(control.size.height),
                    ),
                ));
                let screen = window.screen()?.visibleFrame();
                let placed = MenuByControl {
                    control_top: control.origin.y + control.size.height,
                    control_foot: control.origin.y,
                    menu_height: menu.size().height,
                    screen_foot: screen.origin.y,
                    screen_top: screen.origin.y + screen.size.height,
                };
                Some(NSPoint::new(control.origin.x, placed.menu_top()))
            }
        }
    }
}
