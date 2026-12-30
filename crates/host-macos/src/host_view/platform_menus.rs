use geometry::Point;
use host_apple::{MainThreadWake, MenuEnd, MenusToFollow, ScrollerHost};
use host_contract::MenuAnchor;
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSAppearanceCustomization, NSEvent, NSEventModifierFlags, NSEventType, NSMenu, NSMenuItem,
};
use objc2_foundation::{NSPoint, NSProcessInfo, NSRect, NSSize};

use super::HostContentView;
use crate::MenuByControl;
use crate::application::stop_application;
use crate::platform_menu::new_platform_menu;

/// The menu of `AppKit`'s that is open, the item chosen in it, how the last one ended until the app was told, and what
/// tells the app of that and opens the next one from the main run loop, in a turn of its own.
#[derive(Debug, Default)]
pub struct OpenMenu {
    open_next: Option<MainThreadWake>,
    menu: Option<Retained<NSMenu>>,
    chosen: Option<usize>,
    untold_end: Option<MenuEnd>,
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
        if menus.opens_next {
            self.wake_for_menus();
        }
    }

    fn wake_for_menus(&self) {
        let open_next = self.ivars().following.borrow().open_menu.open_next;
        if let Some(open_next) = open_next {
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
        self.tell_of_ended_menu();
        let Some(described) = self.with_host(ScrollerHost::take_menu_to_open).flatten() else {
            self.go_on_warming_up();
            return;
        };
        // SAFETY: the content view is borrowed until the menu has closed and is let go.
        let menu = unsafe { new_platform_menu(self.mtm(), &described, self) };
        menu.setAppearance(Some(&self.effectiveAppearance()));
        self.ivars().following.borrow_mut().open_menu.menu = Some(menu.clone());
        let opened = self.pop_up(&menu, described.anchor);
        let chosen = {
            let mut following = self.ivars().following.borrow_mut();
            following.open_menu.menu = None;
            following.open_menu.chosen.take()
        };
        let end = if opened {
            MenuEnd::Closed { chosen }
        } else {
            MenuEnd::NotShown
        };
        self.ivars().following.borrow_mut().open_menu.untold_end = Some(end);
        self.tell_of_ended_menu();
        self.go_on_warming_up();
        if self.has_ended() {
            stop_application(self.mtm());
        }
    }

    fn tell_of_ended_menu(&self) {
        let untold_end = self
            .ivars()
            .following
            .borrow_mut()
            .open_menu
            .untold_end
            .take();
        let Some(end) = untold_end else {
            return;
        };
        if self
            .with_host(|host, now| host.menu_ended(end, now))
            .is_none()
        {
            self.ivars().following.borrow_mut().open_menu.untold_end = Some(end);
            self.wake_for_menus();
        }
    }

    fn pop_up(&self, menu: &NSMenu, anchor: MenuAnchor) -> bool {
        if let MenuAnchor::PointOverText(point) = anchor {
            let Some(right_click) = self.right_click_at(point) else {
                return false;
            };
            NSMenu::popUpContextMenu_withEvent_forView(menu, &right_click, self);
            return true;
        }
        let Some(top_left) = self.menu_top_left(menu, anchor) else {
            return false;
        };
        menu.popUpMenuPositioningItem_atLocation_inView(None, top_left, None);
        true
    }

    fn right_click_at(&self, point: Point) -> Option<Retained<NSEvent>> {
        let in_view = NSPoint::new(f64::from(point.x), f64::from(point.y));
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::RightMouseDown,
            self.convertPoint_toView(in_view, None),
            NSEventModifierFlags::empty(),
            NSProcessInfo::processInfo().systemUptime(),
            self.window()?.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
    }

    pub(super) fn go_on_warming_up(&self) {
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
            MenuAnchor::Point(point) | MenuAnchor::PointOverText(point) => {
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
