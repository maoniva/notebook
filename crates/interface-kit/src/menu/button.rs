/// How an item of a menu shows as a button in a row, on a host whose menus have such rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuButton {
    pub(super) short_label: String,
    pub(super) destructive: bool,
    pub(super) in_a_list: bool,
}

impl MenuButton {
    /// A button that shows `short_label` under its item's picture.
    #[must_use]
    pub fn new(short_label: &str) -> Self {
        Self {
            short_label: short_label.to_owned(),
            destructive: false,
            in_a_list: true,
        }
    }

    /// The same button, with the platform's look for what deletes. Its item in a list keeps the look it has.
    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// The same button, whose item is left out where the host shows a list in place of the row, unless `in_a_list`.
    #[must_use]
    pub const fn in_a_list(mut self, in_a_list: bool) -> Self {
        self.in_a_list = in_a_list;
        self
    }
}
