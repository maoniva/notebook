use notebook_model::{
    Alt, AltState, Annotation, AnnotationData, DatePart, GenerationId, GenerationTextOffset,
    GivenDatePart, Id, Reading, SettledDatePart, Source, TextOffset, Time, WrittenDateAnnotation,
};

use crate::error::StoreError;
use crate::rows::{bad_row, offset_bytes};

const SOURCE_RECORD_BYTES: usize = 28;

const ALT_KIND: u8 = 1;
const WRITTEN_DATE_ANNOTATION_KIND: u8 = 2;

const MADE_BY_CORRECTION: u8 = 1;

const UNRESOLVED: u8 = 0;
const RESOLVED: u8 = 1;
const AUTO_RESOLVED: u8 = 2;

const NO_CONFIDENCE: u8 = 255;

const SHOWN_PART: u8 = 0;
const GUESSED_PART: u8 = 1;
const RESOLVED_PART: u8 = 2;
const AUTO_RESOLVED_PART: u8 = 3;
const PART_STATE_BITS: u8 = 0b11;
const DAY_STATE_SHIFT: u8 = 0;
const MONTH_STATE_SHIFT: u8 = 2;
const YEAR_STATE_SHIFT: u8 = 4;
const EVERY_PART_STATE_BITS: u8 = 0b11_1111;

/// A block's sources as `blocks.sources` holds them.
pub fn sources_to_bytes(sources: &[Source]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(sources.len() * SOURCE_RECORD_BYTES);
    for source in sources {
        bytes.extend_from_slice(&offset_bytes(source.start));
        bytes.extend_from_slice(&offset_bytes(source.end));
        bytes.extend_from_slice(&source.generation.id().to_bytes());
        bytes.extend_from_slice(&source.generation_start.get().to_le_bytes());
    }
    bytes
}

/// The sources of a block with the text `text`, from what `blocks.sources` holds.
pub fn sources_from_bytes(text: &str, bytes: &[u8]) -> Result<Vec<Source>, StoreError> {
    let (records, rest) = bytes.as_chunks::<SOURCE_RECORD_BYTES>();
    if !rest.is_empty() {
        return Err(bad_row("the sources are not whole 28-byte records"));
    }
    records
        .iter()
        .map(|record| {
            let mut record = Records(record);
            Ok(Source {
                start: record.text_offset(text)?,
                end: record.text_offset(text)?,
                generation: record.generation()?,
                generation_start: record.generation_text_offset()?,
            })
        })
        .collect()
}

/// A block's annotations as `blocks.annotations` holds them.
pub fn annotations_to_bytes(annotations: &[Annotation]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for annotation in annotations {
        bytes.extend_from_slice(&offset_bytes(annotation.start));
        bytes.extend_from_slice(&offset_bytes(annotation.end));
        match &annotation.data {
            AnnotationData::Alt(alt) => {
                bytes.push(ALT_KIND);
                push_alt(&mut bytes, alt);
            }
            AnnotationData::WrittenDateAnnotation(date) => {
                bytes.push(WRITTEN_DATE_ANNOTATION_KIND);
                push_date(&mut bytes, *date);
            }
        }
    }
    bytes
}

/// The annotations of a block with the text `text`, from what `blocks.annotations` holds.
pub fn annotations_from_bytes(text: &str, bytes: &[u8]) -> Result<Vec<Annotation>, StoreError> {
    let mut records = Records(bytes);
    let mut annotations = Vec::new();
    while !records.0.is_empty() {
        annotations.push(Annotation {
            start: records.text_offset(text)?,
            end: records.text_offset(text)?,
            data: match records.byte()? {
                ALT_KIND => AnnotationData::Alt(read_alt(&mut records)?),
                WRITTEN_DATE_ANNOTATION_KIND => {
                    AnnotationData::WrittenDateAnnotation(read_date(&mut records)?)
                }
                kind => return Err(bad_row(format!("an annotation of the unknown kind {kind}"))),
            },
        });
    }
    Ok(annotations)
}

fn push_alt(bytes: &mut Vec<u8>, alt: &Alt) {
    bytes.push(if alt.made_by_correction {
        MADE_BY_CORRECTION
    } else {
        0
    });
    let (state, settled_at) = match alt.state {
        AltState::Unresolved => (UNRESOLVED, None),
        AltState::Resolved(time) => (RESOLVED, Some(time)),
        AltState::AutoResolved(time) => (AUTO_RESOLVED, Some(time)),
    };
    bytes.push(state);
    if let Some(time) = settled_at {
        bytes.extend_from_slice(&time.unix_millis().to_le_bytes());
    }
    bytes.extend_from_slice(&alt.generation.id().to_bytes());
    bytes.extend_from_slice(&alt.generation_start.get().to_le_bytes());
    bytes.extend_from_slice(&alt.generation_end.get().to_le_bytes());
    bytes.push(u8::try_from(alt.readings.len()).expect("a block's alt has at most 255 readings"));
    for reading in &alt.readings {
        bytes.push(reading.confidence.unwrap_or(NO_CONFIDENCE));
        let length = u16::try_from(reading.text.len())
            .expect("a block's reading is at most 65,535 bytes long");
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(reading.text.as_bytes());
    }
}

fn read_alt(records: &mut Records<'_>) -> Result<Alt, StoreError> {
    let made_by_correction = match records.byte()? {
        0 => false,
        MADE_BY_CORRECTION => true,
        flags => return Err(bad_row(format!("an alt with the unknown flags {flags}"))),
    };
    let state = match records.byte()? {
        UNRESOLVED => AltState::Unresolved,
        RESOLVED => AltState::Resolved(records.time()?),
        AUTO_RESOLVED => AltState::AutoResolved(records.time()?),
        state => return Err(bad_row(format!("an alt in the unknown state {state}"))),
    };
    let generation = records.generation()?;
    let generation_start = records.generation_text_offset()?;
    let generation_end = records.generation_text_offset()?;
    let reading_count = records.byte()?;
    let readings = (0..reading_count)
        .map(|_| read_reading(records))
        .collect::<Result<_, _>>()?;
    Ok(Alt {
        made_by_correction,
        state,
        generation,
        generation_start,
        generation_end,
        readings,
    })
}

fn read_reading(records: &mut Records<'_>) -> Result<Reading, StoreError> {
    let confidence = match records.byte()? {
        NO_CONFIDENCE => None,
        confidence => Some(confidence),
    };
    let length = usize::from(records.short_number()?);
    let text = std::str::from_utf8(records.take(length)?)
        .map_err(|_not_utf_8| bad_row("a reading's text is not UTF-8"))?;
    Ok(Reading {
        text: text.to_owned(),
        confidence,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct StoredDatePart {
    state: u8,
    value: u16,
}

impl StoredDatePart {
    fn given(part: GivenDatePart) -> Self {
        Self {
            state: match part {
                GivenDatePart::Shown(_) => SHOWN_PART,
                GivenDatePart::Guessed(_) => GUESSED_PART,
            },
            value: part.value().unwrap_or(0),
        }
    }

    fn held(part: DatePart) -> Self {
        match part.settled {
            None => Self::given(part.given),
            Some(settled) => Self {
                state: match settled {
                    SettledDatePart::Resolved(_) => RESOLVED_PART,
                    SettledDatePart::AutoResolved(_) => AUTO_RESOLVED_PART,
                },
                value: settled.value(),
            },
        }
    }
}

fn push_date(bytes: &mut Vec<u8>, date: WrittenDateAnnotation) {
    let parts = [date.day, date.month, date.year];
    push_date_parts(bytes, parts.map(StoredDatePart::held));
    push_date_parts(bytes, parts.map(|part| StoredDatePart::given(part.given)));
}

fn push_date_parts(bytes: &mut Vec<u8>, [day, month, year]: [StoredDatePart; 3]) {
    let day_of_month = u8::try_from(day.value).expect("a block's date has a day up to 31");
    let month_of_year = u8::try_from(month.value).expect("a block's date has a month up to 12");
    bytes.push(
        day.state << DAY_STATE_SHIFT
            | month.state << MONTH_STATE_SHIFT
            | year.state << YEAR_STATE_SHIFT,
    );
    bytes.push(day_of_month);
    bytes.push(month_of_year);
    bytes.extend_from_slice(&year.value.to_le_bytes());
}

fn read_date(records: &mut Records<'_>) -> Result<WrittenDateAnnotation, StoreError> {
    let held = read_date_parts(records)?;
    let given = read_date_parts(records)?;
    Ok(WrittenDateAnnotation {
        day: date_part(held[0], given[0])?,
        month: date_part(held[1], given[1])?,
        year: date_part(held[2], given[2])?,
    })
}

fn read_date_parts(records: &mut Records<'_>) -> Result<[StoredDatePart; 3], StoreError> {
    let states = records.byte()?;
    if states & !EVERY_PART_STATE_BITS != 0 {
        return Err(bad_row("a date whose states hold a bit that names none"));
    }
    let part = |shift: u8, value| StoredDatePart {
        state: states >> shift & PART_STATE_BITS,
        value,
    };
    Ok([
        part(DAY_STATE_SHIFT, u16::from(records.byte()?)),
        part(MONTH_STATE_SHIFT, u16::from(records.byte()?)),
        part(YEAR_STATE_SHIFT, records.short_number()?),
    ])
}

fn date_part(held: StoredDatePart, given: StoredDatePart) -> Result<DatePart, StoreError> {
    let given_value = (given.value != 0).then_some(given.value);
    let given_part = match given.state {
        SHOWN_PART => GivenDatePart::Shown(
            given_value.ok_or_else(|| bad_row("a shown date part with no value"))?,
        ),
        GUESSED_PART => GivenDatePart::Guessed(given_value),
        _ => {
            return Err(bad_row(
                "a date part the generation gave as resolved or auto-resolved",
            ));
        }
    };
    let settled = match held.state {
        RESOLVED_PART => Some(SettledDatePart::Resolved(held.value)),
        AUTO_RESOLVED_PART => Some(SettledDatePart::AutoResolved(held.value)),
        _ if held == given => None,
        _ => {
            return Err(bad_row(
                "a date part that is not settled and not as the generation gave it",
            ));
        }
    };
    if settled.is_some() && held.value == 0 {
        return Err(bad_row("a settled date part with no value"));
    }
    Ok(DatePart {
        given: given_part,
        settled,
    })
}

/// The bytes of records not read yet.
struct Records<'a>(&'a [u8]);

impl<'a> Records<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], StoreError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or_else(|| bad_row("the annotations end inside a record"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], StoreError> {
        let taken = self.take(N)?;
        Ok(taken.try_into().expect("taken is N bytes"))
    }

    fn byte(&mut self) -> Result<u8, StoreError> {
        self.array().map(u8::from_le_bytes)
    }

    fn short_number(&mut self) -> Result<u16, StoreError> {
        self.array().map(u16::from_le_bytes)
    }

    fn number(&mut self) -> Result<u32, StoreError> {
        self.array().map(u32::from_le_bytes)
    }

    fn time(&mut self) -> Result<Time, StoreError> {
        self.array()
            .map(|bytes| Time::from_unix_millis(i64::from_le_bytes(bytes)))
    }

    fn text_offset(&mut self, text: &str) -> Result<TextOffset, StoreError> {
        let byte = usize::try_from(self.number()?)
            .map_err(|error| bad_row(format!("a text offset is too large: {error}")))?;
        TextOffset::new(text, byte).map_err(|error| bad_row(error.to_string()))
    }

    fn generation(&mut self) -> Result<GenerationId, StoreError> {
        self.array()
            .map(|bytes| GenerationId::new(Id::from_bytes(bytes)))
    }

    fn generation_text_offset(&mut self) -> Result<GenerationTextOffset, StoreError> {
        self.number().map(GenerationTextOffset::new)
    }
}
