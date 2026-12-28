use host_contract::{PlatformMenu, PlatformMenuEntry, PlatformMenuItem};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSColor, NSControlStateValueOn, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSMenu, NSMenuItem,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};

/// A menu of `AppKit`'s that shows what the app described. Each of its items sends `platformMenuItemChosen:` to
/// `target` with the item, whose tag is its place among [`PlatformMenu::items`].
///
/// # Safety
///
/// `target` must answer `platformMenuItemChosen:` with one argument, the item, on the main thread, and outlive the
/// menu.
pub unsafe fn new_platform_menu(
    mtm: MainThreadMarker,
    menu: &PlatformMenu,
    target: &AnyObject,
) -> Retained<NSMenu> {
    let mut next_place = 0;
    // SAFETY: the target answers the selector and outlives the menu, as the caller promises.
    unsafe { new_menu(mtm, &menu.label, &menu.entries, target, &mut next_place) }
}

unsafe fn new_menu(
    mtm: MainThreadMarker,
    label: &str,
    entries: &[PlatformMenuEntry],
    target: &AnyObject,
    next_place: &mut isize,
) -> Retained<NSMenu> {
    let made = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(label));
    made.setAutoenablesItems(false);
    for entry in entries {
        let line = match entry {
            PlatformMenuEntry::Item(item) => {
                // SAFETY: the target answers the selector and outlives the menu, as the caller promises.
                let line = unsafe { new_item(mtm, item, target) };
                line.setTag(*next_place);
                *next_place += 1;
                line
            }
            PlatformMenuEntry::Submenu { label, entries } => {
                // SAFETY: the target answers the selector and outlives the menu, as the caller promises.
                let submenu = unsafe { new_menu(mtm, label, entries, target, next_place) };
                let line = NSMenuItem::new(mtm);
                line.setTitle(&NSString::from_str(label));
                line.setSubmenu(Some(&submenu));
                line
            }
            PlatformMenuEntry::Separator => NSMenuItem::separatorItem(mtm),
        };
        made.addItem(&line);
    }
    made
}

unsafe fn new_item(
    mtm: MainThreadMarker,
    item: &PlatformMenuItem,
    target: &AnyObject,
) -> Retained<NSMenuItem> {
    let made = NSMenuItem::new(mtm);
    let label = NSString::from_str(&item.label);
    made.setTitle(&label);
    if item.destructive && item.enabled {
        made.setAttributedTitle(Some(&in_red(&label)));
    }
    if let Some(second_line) = &item.second_line
        && made.respondsToSelector(sel!(setSubtitle:))
    {
        made.setSubtitle(Some(&NSString::from_str(second_line)));
    }
    if item.checked {
        made.setState(NSControlStateValueOn);
    }
    made.setEnabled(item.enabled);
    // SAFETY: the target answers the selector with the item as its one argument, as the caller promises.
    unsafe { made.setAction(Some(sel!(platformMenuItemChosen:))) };
    // SAFETY: the target outlives the menu, as the caller promises.
    unsafe { made.setTarget(Some(target)) };
    made
}

fn in_red(label: &NSString) -> Retained<NSAttributedString> {
    let colour: Retained<AnyObject> = NSColor::systemRedColor().into();
    let font: Retained<AnyObject> = NSFont::menuFontOfSize(0.0).into();
    // SAFETY: both names are constants AppKit defines before any code runs and never frees.
    let names = unsafe { [NSForegroundColorAttributeName, NSFontAttributeName] };
    let attributes = NSDictionary::from_retained_objects(&names, &[colour, font]);
    // SAFETY: each attribute has the kind of value AppKit names for it: a colour and a font.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            label,
            Some(&attributes),
        )
    }
}
