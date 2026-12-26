/// What the app holds of the menu bar: items in the platform's own application menu, and menus after it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MenuBar {
    /// The items at the top of the application menu, which the platform titles with the app's name and where it keeps
    /// its own items, such as Quit, below a separator.
    pub application_menu: Vec<MenuBarItem>,
    /// The menus after the application menu, in order.
    pub menus: Vec<MenuBarMenu>,
}

impl MenuBar {
    /// Every item, the application menu's first, without the separators.
    pub fn items(&self) -> impl Iterator<Item = &MenuBarItem> {
        self.application_menu
            .iter()
            .chain(self.menus.iter().flat_map(MenuBarMenu::items))
    }
}

/// A menu of the menu bar: its title and what it holds, in order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuBarMenu {
    /// The title shown in the menu bar, such as "File", or in the menu a submenu opens from.
    pub title: String,
    /// Its items, submenus and the separators between them, from the top.
    pub entries: Vec<MenuBarEntry>,
}

impl MenuBarMenu {
    /// Its items, from the top, each submenu's in its place, without the separators.
    pub fn items(&self) -> Box<dyn Iterator<Item = &MenuBarItem> + '_> {
        Box::new(self.entries.iter().flat_map(MenuBarEntry::items))
    }
}

/// One line of a menu of the menu bar.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MenuBarEntry {
    /// An item the person can choose.
    Item(MenuBarItem),
    /// A line that opens a menu of its own beside this one, titled as that menu is.
    Submenu(MenuBarMenu),
    /// A line between two groups of items.
    Separator,
}

impl MenuBarEntry {
    fn items(&self) -> Box<dyn Iterator<Item = &MenuBarItem> + '_> {
        match self {
            Self::Item(item) => Box::new(std::iter::once(item)),
            Self::Submenu(menu) => menu.items(),
            Self::Separator => Box::new(std::iter::empty()),
        }
    }
}

/// An item of a menu of the menu bar, which names an action of the app's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuBarItem {
    /// What the item reads, such as "New Note".
    pub label: String,
    /// The key that chooses it.
    pub key: Option<MenuBarKey>,
    /// The action it names, which comes back when it is chosen.
    pub action: String,
    /// When it can be chosen.
    pub enabled: MenuBarItemEnabled,
    /// Whether a check mark stands beside it, as for a switch that is on.
    pub checked: bool,
}

/// The key that chooses an item of the menu bar, with the platform's command modifier held, and with the others it
/// names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MenuBarKey {
    /// The character the key types alone, in lower case, such as `n` for Command-N on macOS.
    pub character: char,
    /// Whether Shift is held too.
    pub shift: bool,
    /// Whether Alt is held too, which is Option on macOS.
    pub alt: bool,
}

/// When an item of the menu bar can be chosen. An item that cannot be is shown greyed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MenuBarItemEnabled {
    /// Until the app sends the menus again.
    Always,
    /// Not until the app sends the menus again.
    Never,
    /// While the clipboard holds any of these formats. Another app can fill the clipboard without this one hearing of
    /// it, so the host looks at which formats the clipboard holds, and not at its contents, as the menu opens and as
    /// the item's key arrives.
    WhileClipboardHolds(Vec<String>),
}

impl MenuBarItemEnabled {
    /// Whether the item can be chosen now, asking `clipboard_holds` whether the clipboard holds any of some formats
    /// when it turns on that.
    pub fn is_enabled_now(&self, clipboard_holds: impl FnOnce(&[String]) -> bool) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::WhileClipboardHolds(formats) => clipboard_holds(formats),
        }
    }
}
