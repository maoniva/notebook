use std::ops::Range;

use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange, TextStyle};

use crate::{Picture, Role, Theme};

/// A control that does one thing when pressed, which can be shown on and can be disabled, and which a person calls
/// by its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub(crate) face: Face,
    pub(crate) shape: ButtonShape,
    pub(crate) on: bool,
    pub(crate) enabled: bool,
    pub(crate) label: String,
    pub(crate) role: Role,
}

/// Letters in a style, which a lettered button shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letters<'a> {
    /// The letters.
    pub text: &'a str,
    /// Their style.
    pub style: TextStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Text(Box<ParagraphLayout>),
    Picture(Picture),
    Plus,
    Room(Box<ParagraphLayout>),
}

/// How wide a button is, and how it is drawn among its neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonShape {
    /// As wide as it is tall.
    Square,
    /// As wide as its word and the room on each side of it.
    Worded,
    /// One segment of a segmented control, on a track shared with the segments beside it.
    Segment,
}

impl Button {
    /// An enabled square button labelled `label`, not on, that shows `letters`, laid out in the theme's type for
    /// letters.
    pub fn lettered(fonts: &mut Fonts, label: &str, letters: Letters<'_>, theme: &Theme) -> Self {
        Self::of(
            label,
            Face::Text(Box::new(lay_out_label(
                fonts,
                letters.text,
                letters.style,
                theme.sizes.label,
            ))),
            ButtonShape::Square,
        )
    }

    /// An enabled button labelled `word`, not on, as wide as `word` in the theme's type for words and the room on
    /// each side.
    pub fn worded(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        Self::of(
            word,
            Face::Text(Box::new(lay_out_label(
                fonts,
                word,
                TextStyle::PLAIN,
                theme.sizes.words,
            ))),
            ButtonShape::Worded,
        )
    }

    /// An enabled button labelled `word`, not on, as wide as [`Self::worded`] makes it for `word`, which draws its
    /// fill but no word: room for a control the platform draws over it.
    pub fn worded_room(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        Self::of(
            word,
            Face::Room(Box::new(lay_out_label(
                fonts,
                word,
                TextStyle::PLAIN,
                theme.sizes.words,
            ))),
            ButtonShape::Worded,
        )
    }

    /// An enabled segment of a segmented control labelled `label`, not on, that shows `text` in the theme's type for
    /// segments.
    pub fn segment(fonts: &mut Fonts, label: &str, text: &str, theme: &Theme) -> Self {
        let mut segment = Self::of(
            label,
            Face::Text(Box::new(lay_out_label(
                fonts,
                text,
                TextStyle::PLAIN,
                theme.sizes.segment_label,
            ))),
            ButtonShape::Segment,
        );
        segment.role = Role::Segment;
        segment
    }

    /// An enabled square button labelled `label`, not on, that shows `picture`.
    #[must_use]
    pub fn pictured(label: &str, picture: Picture) -> Self {
        Self::of(label, Face::Picture(picture), ButtonShape::Square)
    }

    /// An enabled square button labelled `label`, not on, that shows a plus: two bars
    /// [`ControlSizes::plus_length`] long crossing at the button's middle, each with its edges on the device pixels.
    ///
    /// [`ControlSizes::plus_length`]: crate::ControlSizes::plus_length
    #[must_use]
    pub fn plus(label: &str) -> Self {
        Self::of(label, Face::Plus, ButtonShape::Square)
    }

    /// The same button, as one that opens a menu: a [`Role::MenuButton`].
    #[must_use]
    pub const fn opening_menu(mut self) -> Self {
        self.role = Role::MenuButton;
        self
    }

    /// The same button, as an item of a menu: a [`Role::MenuItem`].
    #[must_use]
    pub const fn as_menu_item(mut self) -> Self {
        self.role = Role::MenuItem;
        self
    }

    /// How wide the button is and how it is drawn among its neighbours.
    #[must_use]
    pub const fn shape(&self) -> ButtonShape {
        self.shape
    }

    /// What a person calls it.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    fn of(label: &str, face: Face, shape: ButtonShape) -> Self {
        Self {
            face,
            shape,
            on: false,
            enabled: true,
            label: label.to_owned(),
            role: Role::Button,
        }
    }

    pub(crate) fn width(&self, theme: &Theme) -> f32 {
        let sizes = &theme.sizes;
        match (&self.shape, &self.face) {
            (ButtonShape::Square, _) => f32::from(sizes.control_size),
            (ButtonShape::Segment, _) => f32::from(sizes.segment_width),
            (ButtonShape::Worded, Face::Text(label) | Face::Room(label)) => {
                label.width().ceil() + f32::from(sizes.word_side_padding * 2)
            }
            (ButtonShape::Worded, Face::Picture(_) | Face::Plus) => {
                f32::from(sizes.control_size + sizes.word_side_padding * 2)
            }
        }
    }
}

fn lay_out_label(
    fonts: &mut Fonts,
    text: &str,
    style: TextStyle,
    paragraph_style: ParagraphStyle,
) -> ParagraphLayout {
    let styled_ranges = [StyledRange {
        range: Range {
            start: 0,
            end: text.len(),
        },
        style,
    }];
    fonts.lay_out_paragraph(
        Paragraph {
            text,
            styled_ranges: &styled_ranges,
            style: paragraph_style,
        },
        u16::MAX,
    )
}
