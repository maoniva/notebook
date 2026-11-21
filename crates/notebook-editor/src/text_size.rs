/// Which way a change of the text size steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSizeChange {
    /// To the next larger size.
    Larger,
    /// To the next smaller size.
    Smaller,
    /// To the size the app starts at.
    Default,
}

/// The text sizes the keys for the text size step through, in whole pixels from the smallest, and the one the key
/// for the default text size goes back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSizeSteps {
    /// The sizes, smallest first.
    pub sizes: &'static [u16],
    /// The default size.
    pub default: u16,
}

impl TextSizeSteps {
    /// The size `change` steps `text_size` to: the next size up or down, staying at the largest or smallest, or the
    /// default.
    #[must_use]
    pub fn stepped(self, text_size: u16, change: TextSizeChange) -> u16 {
        let larger = self.sizes.iter().copied().find(|size| *size > text_size);
        let smaller = self
            .sizes
            .iter()
            .rev()
            .copied()
            .find(|size| *size < text_size);
        match change {
            TextSizeChange::Larger => larger.unwrap_or(text_size),
            TextSizeChange::Smaller => smaller.unwrap_or(text_size),
            TextSizeChange::Default => self.default,
        }
    }
}
