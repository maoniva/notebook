use drawing::DisplayList;

/// What a part drawn of a notebook view is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrawnPartKind {
    /// A note date.
    NoteDate,
    /// A note separator.
    NoteSeparator,
    /// A block at its block top.
    Block,
    /// A block drawn away from its block top.
    MovedBlock,
    /// The underlines of composing text.
    ComposingUnderlines,
    /// The caret.
    Caret,
}

/// Where a part drawn of a notebook view lies down the notes, in whole pixels from the content origin: its own
/// height, or, for what is drawn over a block's text, its block's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawnStretch {
    /// Its top.
    pub top: i32,
    /// Its bottom.
    pub bottom: i32,
}

impl DrawnStretch {
    /// Whether some of `other` lies in it.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.top < other.bottom && other.top < self.bottom
    }

    /// Whether some of `other` lies in it, or an end of one on an end of the other.
    #[must_use]
    pub const fn touches(self, other: Self) -> bool {
        self.top <= other.bottom && other.top <= self.bottom
    }

    /// The stretch from the higher top to the lower bottom of the two.
    #[must_use]
    pub fn joined_with(self, other: Self) -> Self {
        Self {
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub(crate) const fn from_top(top: i32, height: u32) -> Self {
        Self {
            top,
            bottom: top.saturating_add_unsigned(height),
        }
    }
}

/// A part drawn of a notebook view, whole.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnPart {
    /// What it is.
    pub kind: DrawnPartKind,
    /// Where it lies.
    pub stretch: DrawnStretch,
    /// What it draws.
    pub items: DisplayList,
}
