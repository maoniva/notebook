use geometry::{Point, Rect, Size};
use host_contract::{
    MenuAnchor, MenuPicture, PlatformMenuButton, PlatformMenuEntry, PlatformMenuItem, SheetArea,
};

const SIDE_OF_A_BUTTON_AT_A_POINT: f32 = 2.0;

/// Where the empty button lies that a menu opens from: the area whose view holds it, and its rectangle there, counted
/// from that area's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuButtonPlace {
    /// Over the app area.
    InAppArea(Rect),
    /// Inside the platform sheet, where a menu of the sheet's views opens.
    InSheet(Rect),
}

/// Where the empty button lies that a menu opens from `anchor`: over the menu's control, or around its point.
#[must_use]
pub const fn menu_button_place(anchor: MenuAnchor) -> MenuButtonPlace {
    let rect = menu_button_rect(anchor);
    if SheetArea::is_place_of(rect.origin) {
        MenuButtonPlace::InSheet(Rect::new(
            SheetArea::from_app_area_coordinates(rect.origin),
            rect.size,
        ))
    } else {
        MenuButtonPlace::InAppArea(rect)
    }
}

const fn menu_button_rect(anchor: MenuAnchor) -> Rect {
    match anchor {
        MenuAnchor::Control { rect, .. } => rect,
        MenuAnchor::Point(point) | MenuAnchor::PointOverText(point) => {
            let half = SIDE_OF_A_BUTTON_AT_A_POINT / 2.0;
            Rect::new(
                Point::new(point.x - half, point.y - half),
                Size::new(SIDE_OF_A_BUTTON_AT_A_POINT, SIDE_OF_A_BUTTON_AT_A_POINT),
            )
        }
    }
}

/// Entries of a menu that `UIKit` shows with no line between them, as an inline menu of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuGroup<'menu> {
    /// Buttons side by side.
    ButtonRow(Vec<Placed<&'menu PlatformMenuButton>>),
    /// Lines, one under another.
    Lines(Vec<MenuLine<'menu>>),
}

/// A line of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuLine<'menu> {
    /// An item that is chosen.
    Item(Placed<&'menu PlatformMenuItem>),
    /// A line that opens a menu of its own.
    Submenu {
        /// Its words.
        label: &'menu str,
        /// What its menu holds, top to bottom.
        groups: Vec<MenuGroup<'menu>>,
    },
}

/// What a menu shows to choose, with its place among [`PlatformMenu::items`](host_contract::PlatformMenu::items).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed<T> {
    /// Its place, which choosing it answers.
    pub place: usize,
    /// The item or the button shown there.
    pub shown: T,
}

/// The groups of a menu of `entries`, top to bottom: its rows of buttons, and then the entries its separators part.
///
/// The rows come first wherever the app lists them, as in the menus of iOS's own apps. Each place still counts the
/// entries as the app lists them. A separator with no entry on one side of it parts nothing.
#[must_use]
pub fn menu_groups(entries: &[PlatformMenuEntry]) -> Vec<MenuGroup<'_>> {
    groups_counting_from(entries, &mut 0)
}

fn groups_counting_from<'menu>(
    entries: &'menu [PlatformMenuEntry],
    next_place: &mut usize,
) -> Vec<MenuGroup<'menu>> {
    let mut rows = Vec::new();
    let mut parted = vec![Vec::new()];
    for entry in entries {
        let line = match entry {
            PlatformMenuEntry::Item(item) => MenuLine::Item(placed(item, next_place)),
            PlatformMenuEntry::Submenu { label, entries } => MenuLine::Submenu {
                label,
                groups: groups_counting_from(entries, next_place),
            },
            PlatformMenuEntry::ButtonRow(buttons) => {
                let buttons = buttons.iter().map(|button| placed(button, next_place));
                rows.push(MenuGroup::ButtonRow(buttons.collect()));
                continue;
            }
            PlatformMenuEntry::Separator => {
                parted.push(Vec::new());
                continue;
            }
        };
        if let Some(lines) = parted.last_mut() {
            lines.push(line);
        }
    }
    let lines = parted.into_iter().filter(|lines| !lines.is_empty());
    rows.extend(lines.map(MenuGroup::Lines));
    rows
}

const fn placed<T>(shown: T, next_place: &mut usize) -> Placed<T> {
    let place = *next_place;
    *next_place += 1;
    Placed { place, shown }
}

/// What a screen reader reads of a button of a menu: its item's whole label, without the ellipsis that says more is
/// asked.
#[must_use]
pub fn spoken_label(button: &PlatformMenuButton) -> &str {
    button.item.label.trim_end_matches('…')
}

/// The name of the system's symbol that draws `picture`.
#[must_use]
pub const fn symbol_name(picture: MenuPicture) -> &'static str {
    match picture {
        MenuPicture::Plus => "plus",
        MenuPicture::Pencil => "pencil",
        MenuPicture::TrashCan => "trash",
    }
}
