use std::error::Error;
use std::fmt;

use crate::{Block, GenerationId, GenerationTextOffset, TextOffset, Time};

const MOST_READINGS: usize = 255;
const LONGEST_READING_BYTES: usize = 65_535;
const WHOLE_CONFIDENCE: u8 = 100;
const LAST_DAY_OF_A_MONTH: u16 = 31;
const MONTHS_OF_A_YEAR: u16 = 12;

/// Data on a stretch of a block's text that is not a format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    /// Where the stretch starts.
    pub start: TextOffset,
    /// Where the stretch ends.
    pub end: TextOffset,
    /// What it says of the stretch.
    pub data: AnnotationData,
}

/// What an [`Annotation`] says of its stretch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnnotationData {
    /// The model was unsure how to read it, or a person corrected it.
    Alt(Alt),
    /// It is the date the note's text says it was written.
    WrittenDateAnnotation(WrittenDateAnnotation),
}

/// The readings of a stretch the model was unsure how to read, or that a correction was made on.
///
/// The reading that shows is the block's text under the stretch. An alt whose reading is empty has a stretch that
/// starts where it ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alt {
    /// Whether a correction made it, on a stretch the model offered no other reading of.
    pub made_by_correction: bool,
    /// Whether it is settled, by whom and when.
    pub state: AltState,
    /// The generation that wrote the stretch.
    pub generation: GenerationId,
    /// Where the stretch it stands on starts in the generation's text.
    pub generation_start: GenerationTextOffset,
    /// Where the stretch it stands on ends in the generation's text.
    pub generation_end: GenerationTextOffset,
    /// Its readings, at least one. The first is the generation's text; the model's others follow in its order.
    pub readings: Vec<Reading>,
}

/// Whether an [`Alt`] is settled, by whom and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AltState {
    /// Nothing settled it.
    Unresolved,
    /// The person settled it at this time.
    Resolved(Time),
    /// The app settled it at this time, on the person's behalf.
    AutoResolved(Time),
}

/// One way an alt's stretch could read. An empty one means the stretch should go.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reading {
    /// The text, with no NUL character and no line break.
    pub text: String,
    /// The model's confidence in it, a whole per cent from 0 to 100, or `None` when it gave none.
    pub confidence: Option<u8>,
}

/// The date a note's text says it was written, in three parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WrittenDateAnnotation {
    /// The day of the month, 1 to 31.
    pub day: DatePart,
    /// The month, 1 to 12.
    pub month: DatePart,
    /// The year, never 0.
    pub year: DatePart,
}

/// The day, the month or the year of a [`WrittenDateAnnotation`]: what the generation gave, and what settled it since.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DatePart {
    /// What the generation gave, which no edit changes.
    pub given: GivenDatePart,
    /// What settled it, or `None` while it is as the generation gave it.
    pub settled: Option<SettledDatePart>,
}

/// A date part as a generation gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GivenDatePart {
    /// The text shows it.
    Shown(u16),
    /// The text does not show it, and the model filled it in or, with `None`, left it open.
    Guessed(Option<u16>),
}

impl GivenDatePart {
    /// The value the generation gave, or `None` when it left the part open.
    #[must_use]
    pub const fn value(self) -> Option<u16> {
        match self {
            Self::Shown(value) => Some(value),
            Self::Guessed(value) => value,
        }
    }
}

/// The value a date part was settled on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettledDatePart {
    /// The person set or confirmed it.
    Resolved(u16),
    /// The app carried it from a part the person resolved.
    AutoResolved(u16),
}

impl SettledDatePart {
    /// The value it was settled on.
    #[must_use]
    pub const fn value(self) -> u16 {
        match self {
            Self::Resolved(value) | Self::AutoResolved(value) => value,
        }
    }
}

impl DatePart {
    /// A part nothing has settled since the generation gave it.
    #[must_use]
    pub const fn as_given(given: GivenDatePart) -> Self {
        Self {
            given,
            settled: None,
        }
    }

    /// The value it holds now, or `None` for a guessed part the generation left open.
    #[must_use]
    pub const fn value(self) -> Option<u16> {
        match self.settled {
            Some(settled) => Some(settled.value()),
            None => self.given.value(),
        }
    }

    fn is_within(self, last: u16) -> bool {
        [self.value(), self.given.value()]
            .into_iter()
            .flatten()
            .all(|value| (1..=last).contains(&value))
    }
}

/// Why annotations cannot be a block's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnotationsError {
    /// An annotation starts before the annotation ahead of it ends.
    OutOfOrder,
    /// An annotation ends before it starts.
    EndsBeforeItStarts,
    /// An annotation ends past the text, or starts or ends inside one of its characters.
    OffTheText,
    /// A written date annotation holds no text.
    WrittenDateAnnotationOverNoText,
    /// The block holds more than one written date annotation.
    SecondWrittenDateAnnotation,
    /// A date part holds, or was given, a day past 31, a month past 12 or the number 0.
    DatePartOutOfRange,
    /// An alt has no reading.
    NoReadings,
    /// An alt has more than 255 readings.
    TooManyReadings,
    /// An alt's stretch of the generation ends before it starts.
    GenerationStretchEndsBeforeItStarts,
    /// A reading holds a NUL character or a line break, one of [`Block::LINE_BREAKS`].
    ReadingHoldsNulOrLineBreak,
    /// A reading is longer than 65,535 bytes.
    ReadingTooLong,
    /// A reading's confidence is over 100 per cent.
    ConfidenceOverAHundred,
}

impl fmt::Display for AnnotationsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfOrder => "a block's annotations must be in order and apart",
            Self::EndsBeforeItStarts => "an annotation cannot end before it starts",
            Self::OffTheText => {
                "an annotation must lie on character boundaries of its block's text"
            }
            Self::WrittenDateAnnotationOverNoText => {
                "a written date annotation must hold some text"
            }
            Self::SecondWrittenDateAnnotation => {
                "a block holds at most one written date annotation"
            }
            Self::DatePartOutOfRange => {
                "a date's day is from 1 to 31, its month from 1 to 12 and its year not 0"
            }
            Self::NoReadings => "an alt must have a reading",
            Self::TooManyReadings => "an alt has at most 255 readings",
            Self::GenerationStretchEndsBeforeItStarts => {
                "an alt's stretch of its generation cannot end before it starts"
            }
            Self::ReadingHoldsNulOrLineBreak => {
                "a reading cannot hold a NUL character or a line break"
            }
            Self::ReadingTooLong => "a reading is at most 65,535 bytes long",
            Self::ConfidenceOverAHundred => "a reading's confidence is at most 100 per cent",
        })
    }
}

impl Error for AnnotationsError {}

pub fn check_annotations(text: &str, annotations: &[Annotation]) -> Result<(), AnnotationsError> {
    let mut written_date_annotations = 0;
    for annotation in annotations {
        if annotation.end < annotation.start {
            return Err(AnnotationsError::EndsBeforeItStarts);
        }
        if !annotation.start.is_in(text) || !annotation.end.is_in(text) {
            return Err(AnnotationsError::OffTheText);
        }
        match &annotation.data {
            AnnotationData::Alt(alt) => check_alt(alt)?,
            AnnotationData::WrittenDateAnnotation(date) => {
                if annotation.start == annotation.end {
                    return Err(AnnotationsError::WrittenDateAnnotationOverNoText);
                }
                check_date(*date)?;
                written_date_annotations += 1;
            }
        }
    }
    let out_of_order = annotations
        .windows(2)
        .any(|pair| matches!(pair, [ahead, behind] if behind.start < ahead.end));
    if out_of_order {
        Err(AnnotationsError::OutOfOrder)
    } else if written_date_annotations > 1 {
        Err(AnnotationsError::SecondWrittenDateAnnotation)
    } else {
        Ok(())
    }
}

fn check_alt(alt: &Alt) -> Result<(), AnnotationsError> {
    if alt.generation_end < alt.generation_start {
        return Err(AnnotationsError::GenerationStretchEndsBeforeItStarts);
    }
    if alt.readings.is_empty() {
        return Err(AnnotationsError::NoReadings);
    }
    if alt.readings.len() > MOST_READINGS {
        return Err(AnnotationsError::TooManyReadings);
    }
    alt.readings.iter().try_for_each(check_reading)
}

fn check_reading(reading: &Reading) -> Result<(), AnnotationsError> {
    if Block::text_problem(&reading.text).is_some() {
        Err(AnnotationsError::ReadingHoldsNulOrLineBreak)
    } else if reading.text.len() > LONGEST_READING_BYTES {
        Err(AnnotationsError::ReadingTooLong)
    } else if reading.confidence > Some(WHOLE_CONFIDENCE) {
        Err(AnnotationsError::ConfidenceOverAHundred)
    } else {
        Ok(())
    }
}

fn check_date(date: WrittenDateAnnotation) -> Result<(), AnnotationsError> {
    if date.day.is_within(LAST_DAY_OF_A_MONTH)
        && date.month.is_within(MONTHS_OF_A_YEAR)
        && date.year.is_within(u16::MAX)
    {
        Ok(())
    } else {
        Err(AnnotationsError::DatePartOutOfRange)
    }
}
