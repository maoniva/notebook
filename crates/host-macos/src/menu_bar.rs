use host_contract::MenuBarMenu;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

/// Puts the app's menus in the menu bar after the application's own menu, in place of those it put there before.
///
/// Each item sends `menuBarItemChosen:` to `target`, with the item, whose represented object is its action's name.
///
/// # Safety
///
/// `target` must answer `menuBarItemChosen:` with one argument, the item, on the main thread, and outlive the menus.
pub unsafe fn set_app_menus(mtm: MainThreadMarker, menus: &[MenuBarMenu], target: &AnyObject) {
    let application = NSApplication::sharedApplication(mtm);
    let menu_bar = application.mainMenu().unwrap_or_else(|| {
        let menu_bar = NSMenu::new(mtm);
        menu_bar.addItem(&NSMenuItem::new(mtm));
        application.setMainMenu(Some(&menu_bar));
        menu_bar
    });
    while menu_bar.numberOfItems() > 1 {
        menu_bar.removeItemAtIndex(menu_bar.numberOfItems() - 1);
    }
    for menu in menus {
        let menu_item = NSMenuItem::new(mtm);
        let submenu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&menu.title));
        for item in &menu.items {
            let key = item.key.map(String::from).unwrap_or_default();
            // SAFETY: the item is made on the main thread with a title, the selector the caller promises the target
            // answers, and a key equivalent, which is what the initialiser takes.
            let made = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(&item.label),
                    Some(sel!(menuBarItemChosen:)),
                    &NSString::from_str(&key),
                )
            };
            // SAFETY: the target answers the item's selector, as the caller promises, and outlives the menu.
            unsafe { made.setTarget(Some(target)) };
            let action: Retained<AnyObject> = NSString::from_str(&item.action).into();
            // SAFETY: the represented object is an immutable string, which the item retains.
            unsafe { made.setRepresentedObject(Some(&action)) };
            submenu.addItem(&made);
        }
        menu_item.setSubmenu(Some(&submenu));
        menu_bar.addItem(&menu_item);
    }
}

/// The name of the action an item of the app's menus names, as [`set_app_menus`] gave it.
pub fn action_of(item: &NSMenuItem) -> Option<String> {
    let action = item.representedObject()?;
    let action = action.downcast::<NSString>().ok()?;
    Some(action.to_string())
}
