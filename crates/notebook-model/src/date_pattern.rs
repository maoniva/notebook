use crate::Block;
use crate::civil_day::CivilDay;

const LONGEST_PATTERN_BYTES: usize = 64;
const QUOTE: char = '\'';
const CODES: [(&str, DateCode); 10] = [
    ("EEEE", DateCode::Weekday),
    ("EEE", DateCode::ShortWeekday),
    ("d", DateCode::Day),
    ("dd", DateCode::DayOfTwoFigures),
    ("MMMM", DateCode::MonthName),
    ("MMM", DateCode::ShortMonthName),
    ("MM", DateCode::MonthOfTwoFigures),
    ("M", DateCode::Month),
    ("yy", DateCode::YearOfTwoFigures),
    ("yyyy", DateCode::Year),
];

/// A pattern of Unicode's date codes that reads, such as `EEEE, MMMM d, yyyy`, which writes a day in English.
///
/// Its codes are `EEEE`, `EEE`, `d`, `dd`, `MMMM`, `MMM`, `MM`, `M`, `yy` and `yyyy`. Words go in single quotes, two
/// single quotes are one, and any other character that is no letter and no line break stands for itself.
/// Two patterns are equal when their texts are, not when they write the same words.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DatePattern {
    text: String,
    parts: Vec<DatePatternPart>,
}

/// Why a pattern does not read as a [`DatePattern`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatePatternProblem {
    /// It writes nothing but white space, in quotes or outside.
    Empty,
    /// It is longer than 64 bytes.
    TooLong,
    /// These letters, a run of one letter outside quotes, are no code.
    NoSuchCode(String),
    /// A quote is opened and never closed.
    QuoteLeftOpen,
    /// It holds a line break, one of [`Block::LINE_BREAKS`], in quotes or outside.
    HoldsLineBreak,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum DatePatternPart {
    Code(DateCode),
    Character(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DateCode {
    Weekday,
    ShortWeekday,
    Day,
    DayOfTwoFigures,
    MonthName,
    ShortMonthName,
    MonthOfTwoFigures,
    Month,
    YearOfTwoFigures,
    Year,
}

impl DatePattern {
    /// Reads a pattern.
    ///
    /// # Errors
    ///
    /// The first [`DatePatternProblem`] it has, from its start.
    pub fn read(pattern: &str) -> Result<Self, DatePatternProblem> {
        if pattern.len() > LONGEST_PATTERN_BYTES {
            return Err(DatePatternProblem::TooLong);
        }
        let mut parts = Vec::new();
        let mut rest = pattern;
        while let Some(character) = rest.chars().next() {
            rest = if character == QUOTE {
                read_quoted(&rest[QUOTE.len_utf8()..], &mut parts)?
            } else if character.is_alphabetic() {
                read_code(rest, character, &mut parts)?
            } else {
                parts.push(character_part(character)?);
                &rest[character.len_utf8()..]
            };
        }
        if parts.iter().all(DatePatternPart::is_white_space) {
            return Err(DatePatternProblem::Empty);
        }
        Ok(Self {
            text: pattern.to_owned(),
            parts,
        })
    }

    /// The pattern as it was read.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The day, counted from 1 January 1970, as the pattern writes it.
    #[must_use]
    pub fn words(&self, day: i32) -> String {
        let civil_day = CivilDay::of(day);
        let mut words = String::new();
        for part in &self.parts {
            match part {
                DatePatternPart::Code(code) => words.push_str(&code.words(&civil_day)),
                DatePatternPart::Character(character) => words.push(*character),
            }
        }
        words
    }
}

impl DatePatternPart {
    const fn is_white_space(&self) -> bool {
        matches!(self, Self::Character(character) if character.is_whitespace())
    }
}

fn character_part(character: char) -> Result<DatePatternPart, DatePatternProblem> {
    if Block::LINE_BREAKS.contains(&character) {
        Err(DatePatternProblem::HoldsLineBreak)
    } else {
        Ok(DatePatternPart::Character(character))
    }
}

fn read_code<'a>(
    rest: &'a str,
    letter: char,
    parts: &mut Vec<DatePatternPart>,
) -> Result<&'a str, DatePatternProblem> {
    let after = rest.trim_start_matches(letter);
    let run = &rest[..rest.len() - after.len()];
    let (_, code) = CODES
        .iter()
        .find(|(letters, _)| *letters == run)
        .ok_or_else(|| DatePatternProblem::NoSuchCode(run.to_owned()))?;
    parts.push(DatePatternPart::Code(*code));
    Ok(after)
}

fn read_quoted<'a>(
    after_quote: &'a str,
    parts: &mut Vec<DatePatternPart>,
) -> Result<&'a str, DatePatternProblem> {
    if let Some(after) = after_quote.strip_prefix(QUOTE) {
        parts.push(DatePatternPart::Character(QUOTE));
        return Ok(after);
    }
    let mut rest = after_quote;
    loop {
        let (words, after) = rest
            .split_once(QUOTE)
            .ok_or(DatePatternProblem::QuoteLeftOpen)?;
        for character in words.chars() {
            parts.push(character_part(character)?);
        }
        let Some(after_two_quotes) = after.strip_prefix(QUOTE) else {
            return Ok(after);
        };
        parts.push(DatePatternPart::Character(QUOTE));
        rest = after_two_quotes;
    }
}

impl DateCode {
    fn words(self, day: &CivilDay) -> String {
        match self {
            Self::Weekday => day.weekday_name().to_owned(),
            Self::ShortWeekday => day.short_weekday_name().to_owned(),
            Self::Day => day.day_of_month.to_string(),
            Self::DayOfTwoFigures => format!("{:02}", day.day_of_month),
            Self::MonthName => day.month_name().to_owned(),
            Self::ShortMonthName => day.short_month_name().to_owned(),
            Self::MonthOfTwoFigures => format!("{:02}", day.month),
            Self::Month => day.month.to_string(),
            Self::YearOfTwoFigures => format!("{:02}", day.year.rem_euclid(100)),
            Self::Year => format!("{:04}", day.year),
        }
    }
}
