use geometry::{Point, Rect};
use host_contract::{ComposingClause, InputOffset, InputRange};

use crate::script::block_lines::quoted;
use crate::script::steps::{DrawnFill, Expectation, InputStep, Step};
use crate::script::window_steps::app_area_size;
use crate::script::words::Values;

/// What an input method does to the text input document in a step, beside committing text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMethodInput {
    /// Composing text, over the composing text if there is any and the selection otherwise, with the selection
    /// within it and its clauses, both relative to its start.
    Composes {
        /// The composing text.
        text: String,
        /// The selection within the composing text.
        selection_in_text: InputRange,
        /// The clauses of the composing text, which may be none.
        clauses: Vec<ComposingClause>,
    },
    /// The composition ends, keeping its text.
    EndsComposing,
    /// Text before and after the selection is deleted, measured in UTF-8 bytes from its ends, as Wayland's input
    /// methods ask.
    DeletesAroundSelection {
        /// Bytes before the selection.
        before_bytes: usize,
        /// Bytes after the selection.
        after_bytes: usize,
    },
    /// A range of the input text is replaced with text, wherever the selection is.
    Replaces {
        /// The range.
        range: InputRange,
        /// The text put in its place.
        text: String,
    },
    /// The keyboard puts a word in place of the one in a range, as an undo step of its own.
    Corrects {
        /// The range of the word replaced.
        range: InputRange,
        /// The word put in its place.
        text: String,
    },
    /// A person chooses a word of the platform's menu of suggestions, which goes in place of the selected word as an
    /// undo step of its own.
    PutsSuggestionOverSelection(String),
}

pub fn read_composes(values: &mut Values) -> Result<Step, String> {
    let text = quoted(values)?;
    let end = InputOffset(text.len());
    let mut selection_in_text = InputRange { start: end, end };
    let mut clauses = Vec::new();
    if values.next_is("with") {
        for word in ["with", "caret", "at"] {
            values.exactly(word)?;
        }
        let caret = InputOffset(values.number("a byte offset in the composing text")?);
        selection_in_text = InputRange {
            start: caret,
            end: caret,
        };
    } else if values.next_is("in") {
        values.exactly("in")?;
        values.exactly("clauses")?;
        for clause_words in values.rest().split(|word| !word.quoted && word.text == ",") {
            let mut clause_values = Values::new(clause_words);
            let range = input_range(&mut clause_values)?;
            let active = clause_values.next_is("active");
            if active {
                clause_values.exactly("active")?;
            }
            clause_values.end()?;
            clauses.push(ComposingClause { range, active });
        }
    }
    Ok(Step::Input(InputStep::InputMethod(
        InputMethodInput::Composes {
            text,
            selection_in_text,
            clauses,
        },
    )))
}

pub fn read_deletes(values: &mut Values) -> Result<Step, String> {
    let before_bytes = values.number("a number of bytes")?;
    for word in ["bytes", "before", "and"] {
        values.exactly(word)?;
    }
    let after_bytes = values.number("a number of bytes")?;
    for word in ["bytes", "after"] {
        values.exactly(word)?;
    }
    Ok(Step::Input(InputStep::InputMethod(
        InputMethodInput::DeletesAroundSelection {
            before_bytes,
            after_bytes,
        },
    )))
}

pub fn read_replaces(values: &mut Values) -> Result<Step, String> {
    let range = input_range(values)?;
    values.exactly("with")?;
    let text = quoted(values)?;
    Ok(Step::Input(InputStep::InputMethod(
        InputMethodInput::Replaces { range, text },
    )))
}

pub fn read_keyboard_corrects(values: &mut Values) -> Result<Step, String> {
    let range = input_range(values)?;
    values.exactly("with")?;
    let text = quoted(values)?;
    Ok(Step::Input(InputStep::InputMethod(
        InputMethodInput::Corrects { range, text },
    )))
}

pub fn read_platform_suggests(values: &mut Values) -> Result<Step, String> {
    let text = quoted(values)?;
    for word in ["for", "the", "selection"] {
        values.exactly(word)?;
    }
    Ok(Step::Input(InputStep::InputMethod(
        InputMethodInput::PutsSuggestionOverSelection(text),
    )))
}

pub fn read_expect_composing_range(values: &mut Values) -> Result<Step, String> {
    Ok(Step::Expect(Expectation::ComposingRange(Some(
        input_range(values)?,
    ))))
}

pub fn read_expect_caret_rect_answered(values: &mut Values) -> Result<Step, String> {
    let offset = InputOffset(values.number("an offset in bytes of the input text")?);
    values.exactly("answered")?;
    values.exactly("at")?;
    Ok(Step::Expect(Expectation::CaretRectAnswered {
        offset,
        rect: answered_rect(values)?,
    }))
}

pub fn read_expect_selection_rects_answered(values: &mut Values) -> Result<Step, String> {
    let mut rects = Vec::new();
    loop {
        rects.push(answered_rect(values)?);
        if values.rest_is_empty() {
            return Ok(Step::Expect(Expectation::SelectionRectsAnswered(rects)));
        }
        values.exactly(",")?;
    }
}

pub fn read_expect_fills_drawn(fill: DrawnFill, values: &mut Values) -> Result<Step, String> {
    let mut rects = Vec::new();
    loop {
        rects.push(answered_rect(values)?);
        if values.rest_is_empty() {
            return Ok(Step::Expect(Expectation::FillsDrawn(fill, rects)));
        }
        values.exactly(",")?;
    }
}

fn answered_rect(values: &mut Values) -> Result<Rect, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    Ok(Rect::new(Point::new(x, y), app_area_size(values)?))
}

fn input_range(values: &mut Values) -> Result<InputRange, String> {
    let start = InputOffset(values.number("an offset in bytes")?);
    values.exactly("to")?;
    let end = InputOffset(values.number("an offset in bytes")?);
    if end < start {
        return Err(format!(
            "expected a range whose end is not before its start, but found {} to {}",
            start.0, end.0
        ));
    }
    Ok(InputRange { start, end })
}
