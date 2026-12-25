use host_contract::{MenuBar, MenuBarEntry, MenuBarItem, MenuBarKey, MenuBarMenu};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEventModifierFlags, NSMenu,
    NSMenuItem,
};
use objc2_foundation::NSString;

/// Shows the app's items at the top of the application's own menu, over a separator, and its menus after that menu, in
/// place of those shown there before.
///
/// Menus that hold the same entries as those shown are changed in place, so that a menu the person has open stays, as
/// do the items `AppKit` adds to a menu titled Edit. Each item sends `menuBarItemChosen:` to `target`, with the item,
/// whose represented object is its action's name, and `AppKit` asks `target` whether it is enabled, through
/// `validateMenuItem:`, as its menu opens and as its key arrives.
///
/// # Safety
///
/// `target` must answer `menuBarItemChosen:` and `validateMenuItem:` with one argument, the item, on the main thread,
/// and outlive the menus.
pub unsafe fn show_app_menu_bar(mtm: MainThreadMarker, app: &MenuBar, target: &AnyObject) {
    let application = NSApplication::sharedApplication(mtm);
    let menu_bar = application.mainMenu().unwrap_or_else(|| {
        let menu_bar = NSMenu::new(mtm);
        menu_bar.addItem(&NSMenuItem::new(mtm));
        application.setMainMenu(Some(&menu_bar));
        menu_bar
    });
    // SAFETY: the target answers both selectors and outlives the menus, as the caller promises.
    unsafe { show_in_application_menu(mtm, &menu_bar, &app.application_menu, target) };
    let menus = &app.menus;
    if change_in_place(&menu_bar, menus) {
        return;
    }
    while menu_bar.numberOfItems() > 1 {
        menu_bar.removeItemAtIndex(menu_bar.numberOfItems() - 1);
    }
    for menu in menus {
        // SAFETY: the target answers both selectors and outlives the menus, as the caller promises.
        let menu_item = unsafe { new_item_with_submenu(mtm, menu, target) };
        menu_bar.addItem(&menu_item);
    }
}

unsafe fn new_item_with_submenu(
    mtm: MainThreadMarker,
    menu: &MenuBarMenu,
    target: &AnyObject,
) -> Retained<NSMenuItem> {
    let title = NSString::from_str(&menu.title);
    let submenu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &title);
    for entry in &menu.entries {
        let made = match entry {
            // SAFETY: the target answers both selectors and outlives the menus, as the caller promises.
            MenuBarEntry::Item(item) => unsafe { new_item(mtm, item, target) },
            // SAFETY: the target answers both selectors and outlives the menus, as the caller promises.
            MenuBarEntry::Submenu(menu) => unsafe { new_item_with_submenu(mtm, menu, target) },
            MenuBarEntry::Separator => NSMenuItem::separatorItem(mtm),
        };
        submenu.addItem(&made);
    }
    let menu_item = NSMenuItem::new(mtm);
    menu_item.setTitle(&title);
    menu_item.setSubmenu(Some(&submenu));
    menu_item
}

unsafe fn show_in_application_menu(
    mtm: MainThreadMarker,
    menu_bar: &NSMenu,
    items: &[MenuBarItem],
    target: &AnyObject,
) {
    let Some(application_item) = menu_bar.itemAtIndex(0) else {
        return;
    };
    let menu = application_item.submenu().unwrap_or_else(|| {
        let menu = NSMenu::new(mtm);
        application_item.setSubmenu(Some(&menu));
        menu
    });
    let shown: Vec<Retained<NSMenuItem>> = items_of(&menu)
        .into_iter()
        .take_while(|item| action_of(item).is_some())
        .collect();
    let holds_the_same = shown.len() == items.len()
        && shown
            .iter()
            .zip(items)
            .all(|(shown_item, item)| action_of(shown_item).as_ref() == Some(&item.action));
    if holds_the_same {
        for (shown_item, item) in shown.iter().zip(items) {
            show_label_key_and_check_mark(shown_item, item);
        }
        return;
    }
    if !shown.is_empty() {
        for _ in 0..=shown.len() {
            menu.removeItemAtIndex(0);
        }
    }
    if !items.is_empty() {
        menu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), 0);
    }
    for item in items.iter().rev() {
        // SAFETY: the target answers both selectors and outlives the menu, as the caller promises.
        let made = unsafe { new_item(mtm, item, target) };
        menu.insertItem_atIndex(&made, 0);
    }
}

unsafe fn new_item(
    mtm: MainThreadMarker,
    item: &MenuBarItem,
    target: &AnyObject,
) -> Retained<NSMenuItem> {
    let made = NSMenuItem::new(mtm);
    // SAFETY: the target answers the selector with the item as its one argument, as the caller promises.
    unsafe { made.setAction(Some(sel!(menuBarItemChosen:))) };
    // SAFETY: the target outlives the menu, as the caller promises.
    unsafe { made.setTarget(Some(target)) };
    let action: Retained<AnyObject> = NSString::from_str(&item.action).into();
    // SAFETY: the represented object is an immutable string, which the item retains.
    unsafe { made.setRepresentedObject(Some(&action)) };
    show_label_key_and_check_mark(&made, item);
    made
}

fn change_in_place(menu_bar: &NSMenu, menus: &[MenuBarMenu]) -> bool {
    let shown: Vec<Retained<NSMenu>> = (1..menu_bar.numberOfItems())
        .filter_map(|place| menu_bar.itemAtIndex(place)?.submenu())
        .collect();
    let holds_the_same = shown.len() == menus.len()
        && shown
            .iter()
            .zip(menus)
            .all(|(shown, menu)| shows_the_entries_of(shown, menu));
    if holds_the_same {
        for (shown, menu) in shown.iter().zip(menus) {
            change_entries_in_place(shown, menu);
        }
    }
    holds_the_same
}

fn change_entries_in_place(shown: &NSMenu, menu: &MenuBarMenu) {
    for (shown_item, entry) in items_of(shown).iter().zip(&menu.entries) {
        match entry {
            MenuBarEntry::Item(item) => show_label_key_and_check_mark(shown_item, item),
            MenuBarEntry::Submenu(menu) => {
                if let Some(submenu) = shown_item.submenu() {
                    change_entries_in_place(&submenu, menu);
                }
            }
            MenuBarEntry::Separator => {}
        }
    }
}

fn shows_the_entries_of(shown: &NSMenu, menu: &MenuBarMenu) -> bool {
    let items = items_of(shown);
    let (Some(of_the_app), Some(added_by_appkit)) = (
        items.get(..menu.entries.len()),
        items.get(menu.entries.len()..),
    ) else {
        return false;
    };
    shown.title().to_string() == menu.title
        && added_by_appkit.iter().all(|item| action_of(item).is_none())
        && of_the_app
            .iter()
            .zip(&menu.entries)
            .all(|(shown_item, entry)| match entry {
                MenuBarEntry::Item(item) => action_of(shown_item).as_ref() == Some(&item.action),
                MenuBarEntry::Submenu(menu) => shown_item
                    .submenu()
                    .is_some_and(|submenu| shows_the_entries_of(&submenu, menu)),
                MenuBarEntry::Separator => shown_item.isSeparatorItem(),
            })
}

fn items_of(menu: &NSMenu) -> Vec<Retained<NSMenuItem>> {
    (0..menu.numberOfItems())
        .filter_map(|place| menu.itemAtIndex(place))
        .collect()
}

fn show_label_key_and_check_mark(shown: &NSMenuItem, item: &MenuBarItem) {
    shown.setTitle(&NSString::from_str(&item.label));
    let character = item.key.map(key_equivalent_of);
    shown.setKeyEquivalent(&NSString::from_str(&character.unwrap_or_default()));
    shown.setKeyEquivalentModifierMask(
        item.key
            .map_or(NSEventModifierFlags::Command, modifier_mask_of),
    );
    shown.setState(if item.checked {
        NSControlStateValueOn
    } else {
        NSControlStateValueOff
    });
}

fn key_equivalent_of(key: MenuBarKey) -> String {
    if key.shift {
        key.character.to_uppercase().to_string()
    } else {
        key.character.to_string()
    }
}

fn modifier_mask_of(key: MenuBarKey) -> NSEventModifierFlags {
    let mut held = NSEventModifierFlags::Command;
    if key.shift {
        held |= NSEventModifierFlags::Shift;
    }
    if key.alt {
        held |= NSEventModifierFlags::Option;
    }
    held
}

/// The name of the action an item of the app's menus names, as [`show_app_menu_bar`] gave it.
pub fn action_of(item: &NSMenuItem) -> Option<String> {
    let action = item.representedObject()?;
    let action = action.downcast::<NSString>().ok()?;
    Some(action.to_string())
}
