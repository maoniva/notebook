use text_layout::Fonts;

use crate::{BarButtonContent, ButtonShape, Letters, Picture, Theme};

/// A control that does one thing when pressed, which can be shown on and can be disabled, and which a person calls
/// by its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub(crate) content: BarButtonContent,
    pub(crate) on: bool,
    pub(crate) enabled: bool,
}

impl From<BarButtonContent> for Button {
    fn from(content: BarButtonContent) -> Self {
        Self {
            content,
            on: false,
            enabled: true,
        }
    }
}

impl Button {
    /// An enabled button, not on, of [`BarButtonContent::lettered`].
    pub fn lettered(fonts: &mut Fonts, label: &str, letters: Letters<'_>, theme: &Theme) -> Self {
        BarButtonContent::lettered(fonts, label, letters, theme).into()
    }

    /// An enabled button, not on, of [`BarButtonContent::worded`].
    pub fn worded(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        BarButtonContent::worded(fonts, word, theme).into()
    }

    /// An enabled button, not on, of [`BarButtonContent::worded_room`].
    pub fn worded_room(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        BarButtonContent::worded_room(fonts, word, theme).into()
    }

    /// An enabled segment, not on, of [`BarButtonContent::segment`].
    pub fn segment(fonts: &mut Fonts, label: &str, text: &str, theme: &Theme) -> Self {
        BarButtonContent::segment(fonts, label, text, theme).into()
    }

    /// An enabled button, not on, of [`BarButtonContent::pictured`].
    #[must_use]
    pub fn pictured(label: &str, picture: Picture) -> Self {
        BarButtonContent::pictured(label, picture).into()
    }

    /// An enabled button, not on, of [`BarButtonContent::plus`].
    #[must_use]
    pub fn plus(label: &str) -> Self {
        BarButtonContent::plus(label).into()
    }

    /// The same button, as [`BarButtonContent::opening_menu`].
    #[must_use]
    pub fn opening_menu(mut self) -> Self {
        self.content = self.content.opening_menu();
        self
    }

    /// The same button, as [`BarButtonContent::as_menu_item`].
    #[must_use]
    pub fn as_menu_item(mut self) -> Self {
        self.content = self.content.as_menu_item();
        self
    }

    /// How wide the button is and how it is drawn among its neighbours.
    #[must_use]
    pub const fn shape(&self) -> ButtonShape {
        self.content.shape
    }

    /// What a person calls it.
    #[must_use]
    pub fn label(&self) -> &str {
        self.content.label()
    }
}
