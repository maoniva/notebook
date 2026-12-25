use std::collections::VecDeque;

use geometry::{Point, Rect};
use host_contract::{Appearance, Frame, HostRequest, RequestId, ServiceRequest, ServiceResult};
use host_test::TestSpellChecker;

use crate::drawn_items::{DrawnItem, DrawnShape, SAME_PLACE_SLACK, drawn_items, glyphs_drawn_from};
use crate::script::block_lines::quoted;
use crate::script::drawn_in_steps::{number, themes};
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about spelling: the script's checker answering, or an expectation of what the app asked it or drew.
#[derive(Clone, Debug, PartialEq)]
pub enum SpellingStep {
    CheckerAnswers,
    CheckerHoldsAnswers,
    ExpectAskedAbout(Vec<String>),
    ExpectUnderlined(Vec<UnderlinedWord>),
}

/// The row of dots under a misspelled word, or under the part of it on one line.
#[derive(Clone, Debug, PartialEq)]
pub struct UnderlinedWord {
    pub text: String,
    /// The row's left end and the top of its dots.
    pub left_top: Point,
    /// From the left of its first dot to the right of its last.
    pub width: f32,
}

/// The steps about spelling, read beside the others.
pub const SPELLING_STEPS: &[(&str, ReadStep)] = &[
    ("spell checker answers", |_| {
        Ok(Step::Spelling(SpellingStep::CheckerAnswers))
    }),
    ("spell checker holds answers", |_| {
        Ok(Step::Spelling(SpellingStep::CheckerHoldsAnswers))
    }),
    ("expect spelling asked about", read_expect_asked_about),
    ("expect misspelled words underlined", |values| {
        Ok(Step::Spelling(SpellingStep::ExpectUnderlined(
            values.list_or_none(read_underlined_word)?,
        )))
    }),
];

fn read_expect_asked_about(values: &mut Values) -> Result<Step, String> {
    let mut texts = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
    } else {
        texts.push(quoted(values)?);
        while !values.rest_is_empty() {
            texts.push(quoted(values)?);
        }
    }
    Ok(Step::Spelling(SpellingStep::ExpectAskedAbout(texts)))
}

fn read_underlined_word(values: &mut Values) -> Result<UnderlinedWord, String> {
    let text = quoted(values)?;
    values.exactly("at")?;
    let x = values.number("an x in pixels")?;
    values.exactly(",")?;
    let y = values.number("a y in pixels")?;
    values.exactly("width")?;
    let width = values.number("a width in pixels")?;
    Ok(UnderlinedWord {
        text,
        left_top: Point::new(x, y),
        width,
    })
}

/// The checker of spelling as the script plays it: whether it holds its answers, the requests not answered yet,
/// oldest first, and the texts asked about that no expectation has checked.
#[derive(Debug, Default)]
pub struct ScriptSpellChecker {
    holds_answers: bool,
    unanswered: VecDeque<(RequestId, String)>,
    asked_about: Vec<String>,
}

impl ScriptSpellChecker {
    /// Keeps the requests to find misspelled words among `requests`.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::Service {
                id,
                service: ServiceRequest::FindMisspelledWords { text },
            } = request
            {
                self.unanswered.push_back((*id, text.clone()));
                self.asked_about.push(text.clone());
            }
        }
    }

    /// Keeps every answer from now on until the script tells the checker to give one.
    pub const fn hold_answers(&mut self) {
        self.holds_answers = true;
    }

    /// The answer to the oldest unanswered request, unless the answers are held.
    pub fn answer_unless_held(&mut self) -> Option<(RequestId, ServiceResult)> {
        if self.holds_answers {
            return None;
        }
        self.answer().ok()
    }

    /// The answer to the oldest unanswered request.
    ///
    /// # Errors
    ///
    /// Returns an error when no request is unanswered.
    pub fn answer(&mut self) -> Result<(RequestId, ServiceResult), String> {
        let (id, text) = self.unanswered.pop_front().ok_or(
            "expected a request about spelling to answer, but the app has made none that is unanswered",
        )?;
        let words = TestSpellChecker.misspelled_words(&text);
        Ok((id, ServiceResult::MisspelledWordsFound(words)))
    }

    /// Forgets the requests of an app that is no longer running.
    pub fn forget_requests(&mut self) {
        self.unanswered.clear();
        self.asked_about.clear();
    }

    /// Checks the texts the app asked about since the last check, in order.
    ///
    /// # Errors
    ///
    /// Returns what differed.
    pub fn check_asked_about(&mut self, expected: &[String]) -> Result<(), String> {
        let asked = std::mem::take(&mut self.asked_about);
        if asked == expected {
            return Ok(());
        }
        let said = |texts: &[String]| {
            if texts.is_empty() {
                return "nothing".to_owned();
            }
            let quoted: Vec<String> = texts.iter().map(|text| format!("{text:?}")).collect();
            quoted.join(" ")
        };
        Err(format!(
            "expected spelling asked about {}, but the app asked about {}",
            said(expected),
            said(&asked)
        ))
    }
}

/// Checks that the rows of dots `frame` drew in the colour of misspelled words are `expected`, in drawing order.
///
/// # Errors
///
/// Returns what differed.
pub fn check_underlined(
    frame: Option<&Frame>,
    appearance: Appearance,
    expected: &[UnderlinedWord],
) -> Result<(), String> {
    let frame = frame.ok_or("expected misspelled words underlined, but no frame has been drawn")?;
    let (notebook, _) = themes(appearance);
    let items = drawn_items(frame);
    let dots = items.iter().filter(|item| {
        matches!(item.shape, DrawnShape::RoundedRect { .. })
            && item.colour == notebook.misspelled_word
    });
    let drawn: Vec<UnderlinedWord> = rows_of(dots)
        .into_iter()
        .map(|row| UnderlinedWord {
            text: word_over(frame, row),
            left_top: row.origin,
            width: row.size.width,
        })
        .collect();
    let same = drawn.len() == expected.len()
        && drawn
            .iter()
            .zip(expected)
            .all(|(drawn, expected)| is_drawn_as(drawn, expected));
    if same {
        return Ok(());
    }
    Err(format!(
        "expected misspelled words underlined {}, but the last frame underlined {}",
        said_words(expected),
        said_words(&drawn)
    ))
}

const DOT_PITCH: f32 = 4.0;

fn rows_of<'i>(dots: impl Iterator<Item = &'i DrawnItem>) -> Vec<Rect> {
    let mut rows: Vec<Rect> = Vec::new();
    let mut last_left = 0.0;
    for dot in dots.map(|item| item.bounds) {
        let goes_on = rows.last().is_some_and(|row| {
            (row.origin.y - dot.origin.y).abs() < SAME_PLACE_SLACK
                && (dot.origin.x - last_left - DOT_PITCH).abs() < SAME_PLACE_SLACK
        });
        last_left = dot.origin.x;
        match rows.last_mut() {
            Some(row) if goes_on => *row = row.union(dot),
            _ => rows.push(dot),
        }
    }
    rows
}

fn word_over(frame: &Frame, row: Rect) -> String {
    glyphs_drawn_from(frame, row.origin)
        .chars()
        .take_while(|character| {
            character.is_alphanumeric() || matches!(character, '\'' | '\u{2019}')
        })
        .collect()
}

fn is_drawn_as(drawn: &UnderlinedWord, expected: &UnderlinedWord) -> bool {
    let near = |one: f32, other: f32| (one - other).abs() < SAME_PLACE_SLACK;
    drawn.text == expected.text
        && near(drawn.left_top.x, expected.left_top.x)
        && near(drawn.left_top.y, expected.left_top.y)
        && near(drawn.width, expected.width)
}

fn said_words(words: &[UnderlinedWord]) -> String {
    if words.is_empty() {
        return "none".to_owned();
    }
    let written: Vec<String> = words
        .iter()
        .map(|word| {
            format!(
                "{:?} at {},{} width {}",
                word.text,
                number(word.left_top.x),
                number(word.left_top.y),
                number(word.width)
            )
        })
        .collect();
    written.join(", ")
}
