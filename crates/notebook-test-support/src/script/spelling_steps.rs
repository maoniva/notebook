use std::collections::VecDeque;
use std::ops::Range;

use geometry::{Point, Rect};
use host_contract::{
    Appearance, Capitalize, Frame, HostRequest, PlatformReplacement, RequestId, ServiceFailure,
    ServiceRequest, ServiceResult, SpellChecker,
};
use host_shared::{ReplacementsAskedFor, capital_at_sentence_start};
use host_test::{PlatformReplacementKind, TestSpellChecker};

use crate::drawn_items::{DrawnItem, DrawnShape, SAME_PLACE_SLACK, drawn_items, glyphs_drawn_from};
use crate::script::block_lines::quoted;
use crate::script::drawn_in_steps::{number, themes};
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about spelling: the script's checker answering, or an expectation of what the app asked it or drew.
#[derive(Clone, Debug, PartialEq)]
pub enum SpellingStep {
    CheckerAnswers,
    CheckerRefuses,
    CheckerHoldsAnswers,
    /// The platform's switch for what it puts in place of typed text, one kind of it, turned on or off.
    PlatformReplacementSwitch(PlatformReplacementKind, bool),
    ExpectAskedAbout(Vec<String>),
    ExpectUnderlined(Vec<UnderlinedWord>),
    ExpectLearned(Vec<String>),
    ExpectKeyboardCapitalizes(Capitalize),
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
    ("spell checker refuses", |_| {
        Ok(Step::Spelling(SpellingStep::CheckerRefuses))
    }),
    ("spell checker holds answers", |_| {
        Ok(Step::Spelling(SpellingStep::CheckerHoldsAnswers))
    }),
    ("platform replacement", |values| {
        let kind = values.one_of(
            "corrected words, text replacements, quotes, dashes, capitals or full stops",
            REPLACEMENT_KINDS,
        )?;
        let on = values.one_of("on or off", &[("on", true), ("off", false)])?;
        Ok(Step::Spelling(SpellingStep::PlatformReplacementSwitch(
            kind, on,
        )))
    }),
    ("expect spelling asked about", |values| {
        Ok(Step::Spelling(SpellingStep::ExpectAskedAbout(
            quoted_or_none(values)?,
        )))
    }),
    ("expect spelling learned", |values| {
        Ok(Step::Spelling(SpellingStep::ExpectLearned(quoted_or_none(
            values,
        )?)))
    }),
    ("expect keyboard asked to capitalize", |values| {
        let capitalize = values.one_of(
            "sentences or nothing",
            &[
                ("sentences", Capitalize::Sentences),
                ("nothing", Capitalize::None),
            ],
        )?;
        Ok(Step::Spelling(SpellingStep::ExpectKeyboardCapitalizes(
            capitalize,
        )))
    }),
    ("expect misspelled words underlined", |values| {
        Ok(Step::Spelling(SpellingStep::ExpectUnderlined(
            values.list_or_none(read_underlined_word)?,
        )))
    }),
];

const REPLACEMENT_KINDS: &[(&str, PlatformReplacementKind)] = &[
    ("corrected words", PlatformReplacementKind::CorrectedWords),
    (
        "text replacements",
        PlatformReplacementKind::TextReplacements,
    ),
    ("quotes", PlatformReplacementKind::Quotes),
    ("dashes", PlatformReplacementKind::Dashes),
    ("capitals", PlatformReplacementKind::Capitals),
    ("full stops", PlatformReplacementKind::FullStops),
];

fn quoted_or_none(values: &mut Values) -> Result<Vec<String>, String> {
    let mut texts = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
    } else {
        texts.push(quoted(values)?);
        while !values.rest_is_empty() {
            texts.push(quoted(values)?);
        }
    }
    Ok(texts)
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
/// oldest first, the texts asked about that no expectation has checked, and the words it was taught.
#[derive(Debug)]
pub struct ScriptSpellChecker {
    ability: SpellChecker,
    holds_answers: bool,
    checker: TestSpellChecker,
    unanswered: VecDeque<(RequestId, ServiceRequest)>,
    asked_about: Vec<String>,
}

impl ScriptSpellChecker {
    /// The checker of a host whose ability is `ability`.
    pub fn of_host(ability: SpellChecker) -> Self {
        Self {
            ability,
            holds_answers: false,
            checker: TestSpellChecker::default(),
            unanswered: VecDeque::new(),
            asked_about: Vec::new(),
        }
    }

    /// Keeps the requests about spelling among `requests`.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            let HostRequest::Service { id, service } = request else {
                continue;
            };
            match service {
                ServiceRequest::FindMisspelledWords { text } => {
                    self.asked_about.push(text.clone());
                }
                ServiceRequest::SuggestSpellings { .. }
                | ServiceRequest::ReplaceTyped { .. }
                | ServiceRequest::LearnSpelling { .. } => {}
                ServiceRequest::WriteClipboard(_)
                | ServiceRequest::ReadClipboard { .. }
                | ServiceRequest::PlayHaptic(_)
                | ServiceRequest::CheckClipboard { .. }
                | ServiceRequest::ReadSecrets { .. }
                | ServiceRequest::WriteSecret { .. }
                | ServiceRequest::DeleteSecret { .. }
                | ServiceRequest::ShowMenu(_)
                | ServiceRequest::ShowAlert(_)
                | ServiceRequest::ShowDayPicker(_)
                | ServiceRequest::MeasureSegmentedControl { .. } => continue,
            }
            self.unanswered.push_back((*id, service.clone()));
        }
    }

    /// Keeps every answer from now on until the script tells the checker to give one.
    pub const fn hold_answers(&mut self) {
        self.holds_answers = true;
    }

    /// Turns the platform's switch for one kind of replacement of typed text on or off.
    pub fn switch(&mut self, kind: PlatformReplacementKind, on: bool) {
        self.checker.switch(kind, on);
    }

    /// The answer to the oldest unanswered request, unless the answers are held. A request about typed text is answered
    /// even then while every switch is off and it asks for no capitals, since no answer could replace anything.
    pub fn answer_unless_held(&mut self) -> Option<(RequestId, ServiceResult)> {
        if !self.holds_answers {
            return self.answer().ok();
        }
        if self.checker.replaces_anything() {
            return None;
        }
        let typed = self.unanswered.iter().position(|(_, service)| {
            matches!(
                service,
                ServiceRequest::ReplaceTyped {
                    with_capitals: false,
                    ..
                }
            )
        })?;
        let (id, _) = self.unanswered.remove(typed)?;
        Some((id, ServiceResult::TypedReplaced(Vec::new())))
    }

    /// The answer to the oldest unanswered request.
    ///
    /// # Errors
    ///
    /// Returns an error when no request is unanswered.
    pub fn answer(&mut self) -> Result<(RequestId, ServiceResult), String> {
        let (id, service) = self.oldest_unanswered()?;
        let result = match service {
            ServiceRequest::FindMisspelledWords { text } => {
                ServiceResult::MisspelledWordsFound(self.checker.misspelled_words(&text))
            }
            ServiceRequest::SuggestSpellings { text, word } => {
                ServiceResult::SpellingsSuggested(self.checker.suggested_spellings(&text[word]))
            }
            ServiceRequest::ReplaceTyped {
                text,
                replaceable,
                corrected_words,
                with_capitals,
            } => {
                let asked_for = ReplacementsAskedFor {
                    corrected_words,
                    capitals: with_capitals,
                };
                ServiceResult::TypedReplaced(self.replace_typed(&text, &replaceable, &asked_for))
            }
            ServiceRequest::LearnSpelling { word } => {
                self.checker.learn(word);
                ServiceResult::SpellingLearned
            }
            ServiceRequest::WriteClipboard(_)
            | ServiceRequest::ReadClipboard { .. }
            | ServiceRequest::PlayHaptic(_)
            | ServiceRequest::CheckClipboard { .. }
            | ServiceRequest::ReadSecrets { .. }
            | ServiceRequest::WriteSecret { .. }
            | ServiceRequest::DeleteSecret { .. }
            | ServiceRequest::ShowMenu(_)
            | ServiceRequest::ShowAlert(_)
            | ServiceRequest::ShowDayPicker(_)
            | ServiceRequest::MeasureSegmentedControl { .. } => {
                unreachable!("the checker keeps no request but those about spelling")
            }
        };
        Ok((id, result))
    }

    fn replace_typed(
        &self,
        text: &str,
        replaceable: &Range<usize>,
        asked_for: &ReplacementsAskedFor,
    ) -> Vec<PlatformReplacement> {
        match self.ability {
            SpellChecker::FindsAndReplaces => {
                self.checker.replace_typed(text, replaceable, asked_for)
            }
            SpellChecker::FindsAndSuggests if asked_for.capitals => {
                capital_at_sentence_start(text, replaceable)
            }
            SpellChecker::FindsAndSuggests | SpellChecker::None => Vec::new(),
        }
    }

    /// The answer to the oldest unanswered request of a checker that is not available.
    ///
    /// # Errors
    ///
    /// Returns an error when no request is unanswered.
    pub fn refuse(&mut self) -> Result<(RequestId, ServiceResult), String> {
        let (id, _) = self.oldest_unanswered()?;
        Ok((id, ServiceResult::Failed(ServiceFailure::Unavailable)))
    }

    fn oldest_unanswered(&mut self) -> Result<(RequestId, ServiceRequest), String> {
        self.unanswered.pop_front().ok_or_else(|| {
            "expected a request about spelling to answer, but the app has made none that is unanswered".to_owned()
        })
    }

    /// Checks the words the checker was taught, in order.
    ///
    /// # Errors
    ///
    /// Returns what differed.
    pub fn check_learned(&self, expected: &[String]) -> Result<(), String> {
        let learned = self.checker.learned_words();
        if learned == expected {
            return Ok(());
        }
        Err(format!(
            "expected spelling learned {}, but the checker was taught {}",
            said_texts(expected, "none"),
            said_texts(learned, "none")
        ))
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
        Err(format!(
            "expected spelling asked about {}, but the app asked about {}",
            said_texts(expected, "nothing"),
            said_texts(&asked, "nothing")
        ))
    }
}

fn said_texts(texts: &[String], none: &str) -> String {
    if texts.is_empty() {
        return none.to_owned();
    }
    let quoted: Vec<String> = texts.iter().map(|text| format!("{text:?}")).collect();
    quoted.join(" ")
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
    let drawn = underlined_words(frame, appearance);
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

/// The rows of dots `frame` drew in the colour of misspelled words, in drawing order.
pub fn underlined_words(frame: &Frame, appearance: Appearance) -> Vec<UnderlinedWord> {
    let (notebook, _) = themes(appearance);
    let items = drawn_items(frame);
    let dots = items.iter().filter(|item| {
        matches!(item.shape, DrawnShape::RoundedRect { .. })
            && item.colour == notebook.misspelled_word
    });
    rows_of(dots)
        .into_iter()
        .map(|row| UnderlinedWord {
            text: word_over(frame, row),
            left_top: row.origin,
            width: row.size.width,
        })
        .collect()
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
