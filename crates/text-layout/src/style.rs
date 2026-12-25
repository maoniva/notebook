use std::ops::{Range, RangeInclusive};

use drawing::Colour;

/// A family of fonts, upright and italic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// Inter, whose weights go from 100 to 900.
    Inter,
    /// EB Garamond, whose weights go from 400 to 800. A character it lacks is drawn in Inter.
    EbGaramond,
    /// The platform's own font, from the files its host names
    /// ([`Fonts::name_system_font_files`](crate::Fonts::name_system_font_files)), at the optical size of its text size.
    /// It is laid out as Inter where the host names no files or they cannot be read. A character it lacks is drawn in
    /// Inter.
    System,
}

impl FontFamily {
    /// The weights the family has, from its lightest to its heaviest. The system's font is set at Inter's, which it is
    /// laid out as where there is none.
    #[must_use]
    pub const fn weights(self) -> RangeInclusive<u16> {
        match self {
            Self::Inter | Self::System => 100..=900,
            Self::EbGaramond => 400..=800,
        }
    }
}

/// How a paragraph's type is set: its family, its size, its line height and its weights, in whole pixels and the
/// weight axis's units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParagraphStyle {
    /// The family of its fonts.
    pub family: FontFamily,
    /// The font size, in pixels per em.
    pub font_size: u16,
    /// The height of every line, in pixels.
    pub line_height: u16,
    /// The weight of text that is not bold, within [`FontFamily::weights`].
    pub weight: u16,
    /// The weight of bold text, within [`FontFamily::weights`].
    pub bold_weight: u16,
}

/// What a stretch of a paragraph's text looks like beyond its paragraph's style: a set of bold, italic,
/// underline, strikethrough and highlight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextStyle(u8);

impl TextStyle {
    /// No style at all.
    pub const PLAIN: Self = Self(0);
    /// Set at the paragraph's bold weight.
    pub const BOLD: Self = Self(1);
    /// Set from the italic fonts.
    pub const ITALIC: Self = Self(2);
    /// Drawn with a line under it.
    pub const UNDERLINE: Self = Self(4);
    /// Drawn with a line through it.
    pub const STRIKETHROUGH: Self = Self(8);
    /// Drawn over a fill of the highlight colour.
    pub const HIGHLIGHT: Self = Self(16);

    /// This style and `other` together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether this style holds all of `other`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// A stretch of a paragraph's text and its style.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StyledRange {
    /// The stretch, as UTF-8 byte offsets into the paragraph's text.
    pub range: Range<usize>,
    /// Its style.
    pub style: TextStyle,
}

/// A paragraph to lay out: its text, the styles of stretches of it, its style, and its first line's indent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paragraph<'a> {
    /// The text.
    pub text: &'a str,
    /// The stretches of the text that carry a style. Text outside them is plain.
    pub styled_ranges: &'a [StyledRange],
    /// The style of the whole paragraph.
    pub style: ParagraphStyle,
    /// How far right of the lines after it the first line starts, in pixels.
    pub first_line_indent: u16,
}

impl<'a> Paragraph<'a> {
    /// A paragraph of text in `style` with no stretch styled.
    #[must_use]
    pub const fn plain(text: &'a str, style: ParagraphStyle) -> Self {
        Self {
            text,
            styled_ranges: &[],
            style,
            first_line_indent: 0,
        }
    }
}

/// The colours a paragraph is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextColours {
    /// The glyphs, underlines and strikethroughs.
    pub ink: Colour,
    /// The fill behind highlighted text.
    pub highlight: Colour,
}
