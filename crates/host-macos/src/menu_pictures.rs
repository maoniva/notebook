use host_contract::{MenuPicture, PlatformMenuEntry};

/// The pictures of the lines of a menu of `entries`, top to bottom, without those of its submenus.
///
/// `AppKit` lines up words with those beside a picture only between two separators. So where a menu has a picture, the
/// host gives each line without one the room of the widest, and the words of the whole menu line up.
#[must_use]
pub fn pictures_in_menu(entries: &[PlatformMenuEntry]) -> Vec<MenuPicture> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            PlatformMenuEntry::Item(item) => vec![item.picture],
            PlatformMenuEntry::ButtonRow(buttons) => {
                buttons.iter().map(|button| button.item.picture).collect()
            }
            PlatformMenuEntry::Submenu { .. } | PlatformMenuEntry::Separator => Vec::new(),
        })
        .flatten()
        .collect()
}
