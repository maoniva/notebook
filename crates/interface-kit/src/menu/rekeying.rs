use super::{MenuItem, MenuItemKey};

impl<K: MenuItemKey> MenuItem<K> {
    /// The same item, or the same submenu of items, answering what `key` makes of its key.
    #[must_use]
    pub fn with_key<L>(self, key: impl Fn(K) -> L + Copy) -> MenuItem<L> {
        match self {
            Self::Item {
                key: held,
                label,
                second_line,
                picture,
                button,
                checked,
                enabled,
                destructive,
            } => MenuItem::Item {
                key: key(held),
                label,
                second_line,
                picture,
                button,
                checked,
                enabled,
                destructive,
            },
            Self::Submenu { label, items } => MenuItem::Submenu {
                label,
                items: items.into_iter().map(|item| item.with_key(key)).collect(),
            },
            Self::Section => MenuItem::Section,
        }
    }
}
