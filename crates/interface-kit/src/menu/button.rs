/// How an item of a menu shows as a button in a row, on a host whose menus have such rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuButton {
    pub(super) short_label: String,
    pub(super) destructive_in_a_row: bool,
    pub(super) in_a_list: bool,
}

impl MenuButton {
    /// A button that shows `short_label` under its item's picture.
    #[must_use]
    pub fn new(short_label: &str) -> Self {
        Self {
            short_label: short_label.to_owned(),
            destructive_in_a_row: false,
            in_a_list: true,
        }
    }

    /// The same button, with the platform's look for what deletes, which its item has only in a row. An item that is
    /// destructive itself has that look in a row and in a list.
    #[must_use]
    pub const fn destructive_in_a_row(mut self) -> Self {
        self.destructive_in_a_row = true;
        self
    }

    /// The same button, whose item is left out where the host shows a list in place of the row.
    #[must_use]
    pub const fn left_out_of_a_list(mut self) -> Self {
        self.in_a_list = false;
        self
    }
}
