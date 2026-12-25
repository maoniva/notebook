use std::error::Error;
use std::fmt;

/// How deeply a block is nested: a whole number from 0 to 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Indent(u8);

/// Why a number cannot be an [`Indent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentError {
    /// The number is greater than [`Indent::DEEPEST`].
    OutOfRange(u8),
}

impl fmt::Display for IndentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange(depth) => write!(f, "an indent is from 0 to 8, not {depth}"),
        }
    }
}

impl Error for IndentError {}

impl Indent {
    /// The deepest indent.
    pub const DEEPEST: u8 = 8;

    /// Builds an indent of `depth`.
    ///
    /// # Errors
    ///
    /// Returns an error when `depth` is greater than [`Indent::DEEPEST`].
    pub const fn new(depth: u8) -> Result<Self, IndentError> {
        if depth > Self::DEEPEST {
            Err(IndentError::OutOfRange(depth))
        } else {
            Ok(Self(depth))
        }
    }

    /// The depth, from 0 to 8.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A place between two characters of a block's text, counted in UTF-8 bytes from the block's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextOffset(usize);

/// Why a byte count cannot be a [`TextOffset`] in a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOffsetError {
    /// The byte count falls inside a character.
    NotOnCharacterBoundary(usize),
    /// The byte count is beyond the end of the text.
    PastTheEnd(usize),
}

impl fmt::Display for TextOffsetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOnCharacterBoundary(byte) => {
                write!(f, "byte {byte} falls inside a character")
            }
            Self::PastTheEnd(byte) => write!(f, "byte {byte} is past the end of the text"),
        }
    }
}

impl Error for TextOffsetError {}

impl TextOffset {
    /// The start of any text.
    pub const START: Self = Self(0);

    /// The end of `text`.
    #[must_use]
    pub const fn end_of(text: &str) -> Self {
        Self(text.len())
    }

    /// Builds the text offset `byte` bytes into `text`.
    ///
    /// # Errors
    ///
    /// Returns an error when `byte` is past the end of `text` or falls inside one of its characters.
    pub const fn new(text: &str, byte: usize) -> Result<Self, TextOffsetError> {
        if byte > text.len() {
            Err(TextOffsetError::PastTheEnd(byte))
        } else if text.is_char_boundary(byte) {
            Ok(Self(byte))
        } else {
            Err(TextOffsetError::NotOnCharacterBoundary(byte))
        }
    }

    /// The number of UTF-8 bytes before this place.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    pub(crate) const fn is_in(self, text: &str) -> bool {
        text.is_char_boundary(self.0)
    }
}

/// A set of formats: bold, italic, underline, strikethrough and highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Formats(u8);

impl Formats {
    /// No format.
    pub const NONE: Self = Self(0);
    /// Bold.
    pub const BOLD: Self = Self(1);
    /// Italic.
    pub const ITALIC: Self = Self(2);
    /// Underline.
    pub const UNDERLINE: Self = Self(4);
    /// Strikethrough.
    pub const STRIKETHROUGH: Self = Self(8);
    /// Highlight.
    pub const HIGHLIGHT: Self = Self(16);

    /// Each format, alone.
    pub const EACH: [Self; 5] = [
        Self::BOLD,
        Self::ITALIC,
        Self::UNDERLINE,
        Self::STRIKETHROUGH,
        Self::HIGHLIGHT,
    ];

    const ALL_BITS: u8 = {
        let mut bits = 0;
        let mut format = 0;
        while format < Self::EACH.len() {
            bits |= Self::EACH[format].0;
            format += 1;
        }
        bits
    };

    /// These formats and `other` together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// These formats without any of the formats in `other`.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// The formats that are in both these and `other`.
    #[must_use]
    pub const fn shared_with(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Whether these formats hold every format in `other`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether this is no format at all.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    /// One bit per format: bold 1, italic 2, underline 4, strikethrough 8, highlight 16.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// The formats whose bits are set, or `None` when a bit names no format.
    #[must_use]
    pub const fn from_bits(bits: u8) -> Option<Self> {
        if bits & !Self::ALL_BITS == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }
}

/// A stretch of a block's text that carries the same formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    /// Where the span starts.
    pub start: TextOffset,
    /// Where the span ends.
    pub end: TextOffset,
    /// The formats it carries.
    pub formats: Formats,
}
