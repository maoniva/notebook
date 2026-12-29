use std::cell::Cell;
use std::rc::Rc;

use block2::RcBlock;
use geometry::Rect;
use host_contract::PlatformMenu;
use objc2::rc::{Retained, Weak};
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSObject, NSString};
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::{
    NSObjectUIAccessibility as _, UIButton, UIContextMenuConfiguration,
    UIContextMenuConfigurationElementOrder, UIContextMenuInteraction,
    UIContextMenuInteractionAnimating, UIControl, UIEvent, UIResponder, UIView,
};

use crate::platform_menu::new_platform_menu;
use crate::scroll_view::HostScrollView;

pub struct MenuButtonIvars {
    scroll_view: Weak<HostScrollView>,
    chosen: Rc<Cell<Option<usize>>>,
    menu_shows: Cell<bool>,
}

define_class!(
    #[unsafe(super(UIButton, UIControl, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostMenuButton"]
    #[ivars = MenuButtonIvars]
    pub struct MenuButton;

    impl MenuButton {
        #[unsafe(method(pointInside:withEvent:))]
        fn point_inside(&self, _point: CGPoint, _event: Option<&UIEvent>) -> bool {
            false
        }

        #[unsafe(method(contextMenuInteraction:willDisplayMenuForConfiguration:animator:))]
        fn menu_will_display(
            &self,
            interaction: &UIContextMenuInteraction,
            configuration: &UIContextMenuConfiguration,
            animator: Option<&ProtocolObject<dyn UIContextMenuInteractionAnimating>>,
        ) {
            self.ivars().menu_shows.set(true);
            // SAFETY: the superclass takes the same arguments, which are the ones UIKit passed, and returns nothing.
            unsafe {
                let () = msg_send![
                    super(self),
                    contextMenuInteraction: interaction,
                    willDisplayMenuForConfiguration: configuration,
                    animator: animator
                ];
            };
        }

        #[unsafe(method(contextMenuInteraction:willEndForConfiguration:animator:))]
        fn menu_will_end(
            &self,
            interaction: &UIContextMenuInteraction,
            configuration: &UIContextMenuConfiguration,
            animator: Option<&ProtocolObject<dyn UIContextMenuInteractionAnimating>>,
        ) {
            // SAFETY: the superclass takes the same arguments, which are the ones UIKit passed, and returns nothing.
            unsafe {
                let () = msg_send![
                    super(self),
                    contextMenuInteraction: interaction,
                    willEndForConfiguration: configuration,
                    animator: animator
                ];
            };
            self.setIsAccessibilityElement(false, self.mtm());
            self.leave_its_view_once_closed(animator);
            if self.ivars().menu_shows.replace(false)
                && let Some(scroll_view) = self.ivars().scroll_view.load()
            {
                scroll_view.platform_menu_closed(self.ivars().chosen.take());
            }
        }
    }
);

impl MenuButton {
    /// A button for one opening of a menu, on no view until it is placed. It tells `scroll_view` when its menu closes,
    /// and leaves its view once the menu has gone from the screen.
    pub fn new(scroll_view: &HostScrollView, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(MenuButtonIvars {
            scroll_view: Weak::from(scroll_view),
            chosen: Rc::default(),
            menu_shows: Cell::new(false),
        });
        // SAFETY: `initWithFrame:` is UIButton's designated initialiser, and takes a rectangle.
        let button: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        button.setShowsMenuAsPrimaryAction(true);
        button.setPreferredMenuElementOrder(UIContextMenuConfigurationElementOrder::Fixed);
        button.setIsAccessibilityElement(false, mtm);
        button
    }

    /// Puts the button at `place` on `view`, and commits the place, since `UIKit` opens a menu from the place Core
    /// Animation last committed. The commit may lay out, so the app may close the menu in this call.
    pub fn place_on(&self, view: &UIView, place: Rect) {
        view.addSubview(self);
        self.setFrame(CGRect::new(
            CGPoint::new(f64::from(place.origin.x), f64::from(place.origin.y)),
            CGSize::new(f64::from(place.size.width), f64::from(place.size.height)),
        ));
        CATransaction::flush();
    }

    /// Opens `menu` from where the button was put, and answers whether `UIKit` shows it.
    pub fn open(&self, menu: &PlatformMenu) -> bool {
        let chosen = &self.ivars().chosen;
        chosen.set(None);
        self.setMenu(Some(&new_platform_menu(self.mtm(), menu, chosen)));
        self.performPrimaryAction();
        let shows = self.ivars().menu_shows.get();
        if shows {
            self.setAccessibilityLabel(Some(&NSString::from_str(&menu.label)), self.mtm());
            self.setIsAccessibilityElement(true, self.mtm());
        }
        shows
    }

    fn leave_its_view_once_closed(
        &self,
        animator: Option<&ProtocolObject<dyn UIContextMenuInteractionAnimating>>,
    ) {
        let button = self.retain();
        if let Some(animator) = animator {
            animator.addCompletion(&RcBlock::new(move || button.removeFromSuperview()));
        } else {
            button.removeFromSuperview();
        }
    }

    /// Closes the menu that is open, if one is, with nothing chosen.
    pub fn close_menu(&self) {
        if let Some(interaction) = self.contextMenuInteraction() {
            interaction.dismissMenu();
        }
    }
}
