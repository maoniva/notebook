use crate::host_view::HostContentView;
use crate::pictures_in_menu;
use host_apple::menu_symbol_name;
use host_contract::{MenuPicture, PlatformMenu, PlatformMenuEntry, PlatformMenuItem};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSColor, NSControlStateValueOn, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSImage, NSMenu, NSMenuItem,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};

/// A menu of `AppKit`'s that shows what the app described. Each of its items sends `platformMenuItemChosen:` to
/// `target` with the item, whose tag is its place among [`PlatformMenu::items`], and `target` is the menu's delegate, for
/// [`show_highlight`].
///
/// # Safety
///
/// `target` must outlive the menu.
pub unsafe fn new_platform_menu(
    mtm: MainThreadMarker,
    menu: &PlatformMenu,
    target: &HostContentView,
) -> Retained<NSMenu> {
    let mut next_place = 0;
    // SAFETY: the target outlives the menu, as the caller promises.
    unsafe { new_menu(mtm, &menu.label, &menu.entries, target, &mut next_place) }
}

unsafe fn new_menu(
    mtm: MainThreadMarker,
    label: &str,
    entries: &[PlatformMenuEntry],
    target: &HostContentView,
    next_place: &mut isize,
) -> Retained<NSMenu> {
    let made = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(label));
    made.setAutoenablesItems(false);
    made.setDelegate(Some(ProtocolObject::from_ref(target)));
    let blank_picture = blank_picture_as_wide_as_the_widest(&pictures_in_menu(entries));
    let add_item = |item: &PlatformMenuItem, next_place: &mut isize| {
        // SAFETY: the target outlives the menu, as the caller promises.
        let line = unsafe { new_item(mtm, item, blank_picture.as_deref(), target) };
        line.setTag(*next_place);
        *next_place += 1;
        made.addItem(&line);
    };
    for entry in entries {
        match entry {
            PlatformMenuEntry::Item(item) => add_item(item, next_place),
            PlatformMenuEntry::ButtonRow(buttons) => {
                for button in buttons {
                    add_item(&button.item, next_place);
                }
            }
            PlatformMenuEntry::Submenu { label, entries } => {
                // SAFETY: the target outlives the menu, as the caller promises.
                let submenu = unsafe { new_menu(mtm, label, entries, target, next_place) };
                let line = NSMenuItem::new(mtm);
                line.setTitle(&NSString::from_str(label));
                line.setImage(blank_picture.as_deref());
                line.setSubmenu(Some(&submenu));
                made.addItem(&line);
            }
            PlatformMenuEntry::Separator => made.addItem(&NSMenuItem::separatorItem(mtm)),
        }
    }
    made
}

unsafe fn new_item(
    mtm: MainThreadMarker,
    item: &PlatformMenuItem,
    blank_picture: Option<&NSImage>,
    target: &HostContentView,
) -> Retained<NSMenuItem> {
    let made = NSMenuItem::new(mtm);
    let label = NSString::from_str(&item.label);
    made.setTitle(&label);
    if item.destructive && item.enabled {
        let red_label = in_colour(&label, NSColor::systemRedColor());
        made.setAttributedTitle(Some(&red_label));
        // SAFETY: the represented object is an immutable attributed string, which the item retains.
        unsafe { made.setRepresentedObject(Some(&red_label)) };
    }
    if let Some(second_line) = &item.second_line
        && made.respondsToSelector(sel!(setSubtitle:))
    {
        made.setSubtitle(Some(&NSString::from_str(second_line)));
    }
    match item.picture {
        Some(picture) => made.setImage(symbol_image(picture).as_deref()),
        None => made.setImage(blank_picture),
    }
    if item.checked {
        made.setState(NSControlStateValueOn);
    }
    made.setEnabled(item.enabled);
    // SAFETY: the content view answers the selector with the item as its one argument.
    unsafe { made.setAction(Some(sel!(platformMenuItemChosen:))) };
    // SAFETY: the target outlives the menu, as the caller promises.
    unsafe { made.setTarget(Some(target)) };
    made
}

fn symbol_image(picture: MenuPicture) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(menu_symbol_name(picture)),
        None,
    )
}

fn blank_picture_as_wide_as_the_widest(pictures: &[MenuPicture]) -> Option<Retained<NSImage>> {
    let sizes = pictures
        .iter()
        .filter_map(|picture| Some(symbol_image(*picture)?.size()));
    let widest = sizes.max_by(|one, other| one.width.total_cmp(&other.width))?;
    Some(NSImage::initWithSize(NSImage::alloc(), widest))
}

/// Shows the deletions of a menu made by [`new_platform_menu`] in red but for the highlighted one, whose label is in
/// the colour `AppKit` gives every label over the highlight.
pub fn show_highlight(menu: &NSMenu, highlighted: Option<&NSMenuItem>) {
    for item in menu.itemArray() {
        let red_label = item
            .representedObject()
            .and_then(|represented| represented.downcast::<NSAttributedString>().ok());
        if let Some(red_label) = red_label {
            let is_highlighted = highlighted.is_some_and(|highlighted| *highlighted == *item);
            let label = if is_highlighted {
                in_colour(&red_label.string(), NSColor::selectedMenuItemTextColor())
            } else {
                red_label
            };
            item.setAttributedTitle(Some(&label));
        }
    }
}

fn in_colour(label: &NSString, colour: Retained<NSColor>) -> Retained<NSAttributedString> {
    let colour: Retained<AnyObject> = colour.into();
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
