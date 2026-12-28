use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use host_contract::{PlatformMenu, PlatformMenuEntry, PlatformMenuItem};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{
    UIAction, UIMenu, UIMenuElement, UIMenuElementAttributes, UIMenuElementState, UIMenuOptions,
};

use crate::menu_shape::entries_between_lines;

/// A menu of `UIKit`'s that shows what the app described. An item that is chosen puts its place among
/// [`PlatformMenu::items`] in `chosen`.
pub fn new_platform_menu(
    mtm: MainThreadMarker,
    menu: &PlatformMenu,
    chosen: &Rc<Cell<Option<usize>>>,
) -> Retained<UIMenu> {
    let mut making = MenuMaking {
        mtm,
        chosen,
        next_place: 0,
    };
    UIMenu::menuWithChildren(&making.elements(&menu.entries), mtm)
}

struct MenuMaking<'chosen> {
    mtm: MainThreadMarker,
    chosen: &'chosen Rc<Cell<Option<usize>>>,
    next_place: usize,
}

impl MenuMaking<'_> {
    fn elements(&mut self, entries: &[PlatformMenuEntry]) -> Retained<NSArray<UIMenuElement>> {
        let groups: Vec<Retained<UIMenuElement>> = entries_between_lines(entries)
            .into_iter()
            .map(|group| {
                let lines: Vec<_> = group.iter().filter_map(|entry| self.line(entry)).collect();
                Retained::into_super(UIMenu::menuWithTitle_image_identifier_options_children(
                    &NSString::new(),
                    None,
                    None,
                    UIMenuOptions::DisplayInline,
                    &NSArray::from_retained_slice(&lines),
                    self.mtm,
                ))
            })
            .collect();
        NSArray::from_retained_slice(&groups)
    }

    fn line(&mut self, entry: &PlatformMenuEntry) -> Option<Retained<UIMenuElement>> {
        match entry {
            PlatformMenuEntry::Item(item) => Some(Retained::into_super(self.item(item))),
            PlatformMenuEntry::Submenu { label, entries } => {
                let submenu = UIMenu::menuWithTitle_children(
                    &NSString::from_str(label),
                    &self.elements(entries),
                    self.mtm,
                );
                Some(Retained::into_super(submenu))
            }
            PlatformMenuEntry::Separator => None,
        }
    }

    fn item(&mut self, item: &PlatformMenuItem) -> Retained<UIAction> {
        let place = self.next_place;
        self.next_place += 1;
        let chosen = Rc::clone(self.chosen);
        let choose = RcBlock::new(move |_action: NonNull<UIAction>| chosen.set(Some(place)));
        // SAFETY: the handler is a valid block that takes the action as its one argument, and the action copies it.
        let action = unsafe {
            UIAction::actionWithTitle_image_identifier_handler(
                &NSString::from_str(&item.label),
                None,
                None,
                RcBlock::as_ptr(&choose),
                self.mtm,
            )
        };
        let second_line = item.second_line.as_deref().map(NSString::from_str);
        action.setSubtitle(second_line.as_deref());
        if item.checked {
            action.setState(UIMenuElementState::On);
        }
        let mut attributes = UIMenuElementAttributes::empty();
        attributes.set(UIMenuElementAttributes::Disabled, !item.enabled);
        attributes.set(UIMenuElementAttributes::Destructive, item.destructive);
        action.setAttributes(attributes);
        action
    }
}
