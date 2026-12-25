use std::error::Error;
use std::fmt;

use crate::{GenerationId, TextOffset};

/// A place in a generation's text, counted in UTF-8 bytes from its start.
///
/// A block can name a generation this device does not have, so it is not checked against the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenerationTextOffset(u32);

impl GenerationTextOffset {
    /// The place `byte` bytes into a generation's text.
    #[must_use]
    pub const fn new(byte: u32) -> Self {
        Self(byte)
    }

    /// The number of UTF-8 bytes before this place.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Where a stretch of a block's text came from: a generation, and the stretch of its text that is the same, byte for
/// byte, and so as long.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Source {
    /// Where the stretch starts in the block.
    pub start: TextOffset,
    /// Where the stretch ends in the block.
    pub end: TextOffset,
    /// The generation the text came from.
    pub generation: GenerationId,
    /// Where the stretch starts in the generation's text.
    pub generation_start: GenerationTextOffset,
}

impl Source {
    fn runs_on_into(&self, next: &Self) -> bool {
        let length = self.end.get() - self.start.get();
        let generation_length = next
            .generation_start
            .get()
            .checked_sub(self.generation_start.get())
            .and_then(|length| usize::try_from(length).ok());
        self.end == next.start
            && self.generation == next.generation
            && generation_length == Some(length)
    }
}

/// Why sources cannot be a block's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcesError {
    /// A source starts before the source ahead of it ends.
    OutOfOrder,
    /// A source holds no text.
    Empty,
    /// A source ends past the text, or starts or ends inside one of its characters.
    OffTheText,
    /// Two sources touch and run on in one generation.
    NotJoined,
}

impl fmt::Display for SourcesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfOrder => "a block's sources must be in order and apart",
            Self::Empty => "a source must hold some text",
            Self::OffTheText => "a source must lie on character boundaries of its block's text",
            Self::NotJoined => "touching sources that run on in one generation must be one source",
        })
    }
}

impl Error for SourcesError {}

pub fn check_sources(text: &str, sources: &[Source]) -> Result<(), SourcesError> {
    for source in sources {
        if source.end <= source.start {
            return Err(SourcesError::Empty);
        }
        if !source.start.is_in(text) || !source.end.is_in(text) {
            return Err(SourcesError::OffTheText);
        }
    }
    for pair in sources.windows(2) {
        let [ahead, behind] = pair else { continue };
        if behind.start < ahead.end {
            return Err(SourcesError::OutOfOrder);
        }
        if ahead.runs_on_into(behind) {
            return Err(SourcesError::NotJoined);
        }
    }
    Ok(())
}
