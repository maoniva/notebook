use geometry::{Point, Rect};

/// A menu the app hands the host for the platform to show
/// ([`ServiceRequest::ShowMenu`](crate::ServiceRequest::ShowMenu)).
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformMenu {
    /// What a person would call it, such as the name of the control it opens from.
    pub label: String,
    /// What it holds, top to bottom.
    pub entries: Vec<PlatformMenuEntry>,
    /// Where it opens.
    pub anchor: MenuAnchor,
}

/// One entry of a menu the platform shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformMenuEntry {
    /// An item that is chosen.
    Item(PlatformMenuItem),
    /// A line that opens a menu of its own.
    Submenu {
        /// Its words.
        label: String,
        /// What its menu holds, top to bottom.
        entries: Vec<Self>,
    },
    /// A line between two groups of entries.
    Separator,
}

/// An item of a menu the platform shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformMenuItem {
    /// Its words.
    pub label: String,
    /// A quieter line under them.
    pub second_line: Option<String>,
    /// Whether it shows a check mark.
    pub checked: bool,
    /// Whether it can be chosen; one that cannot is greyed.
    pub enabled: bool,
    /// Whether choosing it deletes or loses something, which the platform shows in its own way.
    pub destructive: bool,
}

/// What a menu opens from, in the app area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuAnchor {
    /// A control, which the platform places the menu beside.
    Control {
        /// Where the control lies.
        rect: Rect,
        /// How far the menu keeps from it, on a platform that lets the app say.
        gap: f32,
    },
    /// A point, as a context menu's.
    Point(Point),
    /// A point over the text the menu acts on, which is what the app's text input document has selected. A platform
    /// that adds items of its own to such a menu, such as macOS's Services, adds them.
    PointOverText(Point),
}

impl PlatformMenu {
    /// Its items in the order [`ServiceResult::MenuClosed`](crate::ServiceResult::MenuClosed) counts them: top to
    /// bottom, a submenu's in the place of the line that opens it.
    #[must_use]
    pub fn items(&self) -> Vec<&PlatformMenuItem> {
        let mut items = Vec::new();
        gather_items(&self.entries, &mut items);
        items
    }
}

fn gather_items<'menu>(
    entries: &'menu [PlatformMenuEntry],
    items: &mut Vec<&'menu PlatformMenuItem>,
) {
    for entry in entries {
        match entry {
            PlatformMenuEntry::Item(item) => items.push(item),
            PlatformMenuEntry::Submenu { entries, .. } => gather_items(entries, items),
            PlatformMenuEntry::Separator => {}
        }
    }
}
