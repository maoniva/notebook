use std::cell::Cell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use host_apple::menu_symbol_name;
use host_contract::{PlatformMenu, PlatformMenuItem};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{
    NSObjectUIAccessibility as _, UIAction, UIImage, UIMenu, UIMenuElement,
    UIMenuElementAttributes, UIMenuElementSize, UIMenuElementState, UIMenuOptions,
};

use crate::menu_shape::{MenuGroup, MenuLine, Placed, menu_groups, spoken_label};

/// A menu of `UIKit`'s that shows what the app described. An item that is chosen puts its place among
/// [`PlatformMenu::items`] in `chosen`.
pub fn new_platform_menu(
    mtm: MainThreadMarker,
    menu: &PlatformMenu,
    chosen: &Rc<Cell<Option<usize>>>,
) -> Retained<UIMenu> {
    let making = MenuMaking { mtm, chosen };
    UIMenu::menuWithChildren(&making.elements(&menu_groups(&menu.entries)), mtm)
}

struct MenuMaking<'chosen> {
    mtm: MainThreadMarker,
    chosen: &'chosen Rc<Cell<Option<usize>>>,
}

impl MenuMaking<'_> {
    fn elements(&self, groups: &[MenuGroup<'_>]) -> Retained<NSArray<UIMenuElement>> {
        let groups: Vec<Retained<UIMenuElement>> = groups
            .iter()
            .map(|group| Retained::into_super(self.group(group)))
            .collect();
        NSArray::from_retained_slice(&groups)
    }

    fn group(&self, group: &MenuGroup<'_>) -> Retained<UIMenu> {
        match group {
            MenuGroup::ButtonRow(buttons) => {
                let buttons: Vec<_> = buttons
                    .iter()
                    .map(|&Placed { place, shown }| {
                        let action = self.item(place, &shown.item, &shown.short_label);
                        let spoken = NSString::from_str(spoken_label(shown));
                        action.setAccessibilityLabel(Some(&spoken), self.mtm);
                        Retained::into_super(action)
                    })
                    .collect();
                let row = self.inline_menu(&buttons);
                row.setPreferredElementSize(UIMenuElementSize::Medium);
                row
            }
            MenuGroup::Lines(lines) => {
                let lines: Vec<_> = lines.iter().map(|line| self.line(line)).collect();
                self.inline_menu(&lines)
            }
        }
    }

    fn inline_menu(&self, elements: &[Retained<UIMenuElement>]) -> Retained<UIMenu> {
        UIMenu::menuWithTitle_image_identifier_options_children(
            &NSString::new(),
            None,
            None,
            UIMenuOptions::DisplayInline,
            &NSArray::from_retained_slice(elements),
            self.mtm,
        )
    }

    fn line(&self, line: &MenuLine<'_>) -> Retained<UIMenuElement> {
        match line {
            MenuLine::Item(Placed { place, shown }) => {
                Retained::into_super(self.item(*place, shown, &shown.label))
            }
            MenuLine::Submenu { label, groups } => {
                Retained::into_super(UIMenu::menuWithTitle_children(
                    &NSString::from_str(label),
                    &self.elements(groups),
                    self.mtm,
                ))
            }
        }
    }

    fn item(&self, place: usize, item: &PlatformMenuItem, words: &str) -> Retained<UIAction> {
        let chosen = Rc::clone(self.chosen);
        let choose = RcBlock::new(move |_action: NonNull<UIAction>| chosen.set(Some(place)));
        let picture = item.picture.and_then(|picture| {
            UIImage::systemImageNamed(&NSString::from_str(menu_symbol_name(picture)))
        });
        // SAFETY: the handler is a valid block that takes the action as its one argument, and the action copies it.
        let action = unsafe {
            UIAction::actionWithTitle_image_identifier_handler(
                &NSString::from_str(words),
                picture.as_deref(),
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
