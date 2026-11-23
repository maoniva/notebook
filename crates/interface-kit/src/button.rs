use std::ops::Range;

use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange, TextStyle};

use crate::{Picture, Theme};

/// A control that does one thing when pressed, which can be shown on and can be disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub(crate) face: Face,
    pub(crate) shape: ButtonShape,
    pub(crate) on: bool,
    pub(crate) enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Text(ParagraphLayout),
    Picture(Picture),
    Plus,
    Room(ParagraphLayout),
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
    /// An enabled square button, not on, whose label is `text` in `style`, laid out in the theme's type for letters.
    pub fn labelled(fonts: &mut Fonts, text: &str, style: TextStyle, theme: &Theme) -> Self {
        Self::of_label(
            lay_out_label(fonts, text, style, theme.sizes.label),
            ButtonShape::Square,
        )
    }

    /// An enabled button, not on, as wide as `word` in the theme's type for words and the room on each side.
    pub fn worded(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        Self::of_label(
            lay_out_label(fonts, word, TextStyle::PLAIN, theme.sizes.words),
            ButtonShape::Worded,
        )
    }

    /// An enabled button, not on, as wide as [`Self::worded`] makes it for `word`, which draws its fill but no word:
    /// room for a control the platform draws over it.
    pub fn worded_room(fonts: &mut Fonts, word: &str, theme: &Theme) -> Self {
        Self {
            face: Face::Room(lay_out_label(
                fonts,
                word,
                TextStyle::PLAIN,
                theme.sizes.words,
            )),
            shape: ButtonShape::Worded,
            on: false,
            enabled: true,
        }
    }

    /// An enabled segment of a segmented control, not on, whose label is `text` in the theme's type for segments.
    pub fn segment(fonts: &mut Fonts, text: &str, theme: &Theme) -> Self {
        Self::of_label(
            lay_out_label(fonts, text, TextStyle::PLAIN, theme.sizes.segment_label),
            ButtonShape::Segment,
        )
    }

    /// An enabled square button, not on, that shows `picture`.
    #[must_use]
    pub const fn pictured(picture: Picture) -> Self {
        Self {
            face: Face::Picture(picture),
            shape: ButtonShape::Square,
            on: false,
            enabled: true,
        }
    }

    /// An enabled square button, not on, that shows a plus: two bars [`ControlSizes::plus_length`] long crossing at
    /// the button's middle, each with its edges on the device pixels.
    ///
    /// [`ControlSizes::plus_length`]: crate::ControlSizes::plus_length
    #[must_use]
    pub const fn plus() -> Self {
        Self {
            face: Face::Plus,
            shape: ButtonShape::Square,
            on: false,
            enabled: true,
        }
    }

    /// How wide the button is and how it is drawn among its neighbours.
    #[must_use]
    pub const fn shape(&self) -> ButtonShape {
        self.shape
    }

    const fn of_label(label: ParagraphLayout, shape: ButtonShape) -> Self {
        Self {
            face: Face::Text(label),
            shape,
            on: false,
            enabled: true,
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
