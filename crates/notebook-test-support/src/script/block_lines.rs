use notebook_model::{Formats, Indent, Kind, Span};

use crate::script::launch_time::utc_time;
use crate::script::list_drag_steps::ListDragExpectation;
use crate::script::steps::{BlockName, Expectation, SavingExpectation, Step};
use crate::script::words::{Values, Word, match_phrase};

/// The words for each kind, which start a block line.
pub const KINDS: &[(&str, Kind)] = &[
    ("body", Kind::Body),
    ("large heading", Kind::LargeHeading),
    ("small heading", Kind::SmallHeading),
    ("bullet", Kind::Bullet),
    ("dash", Kind::Dash),
    ("numbered", Kind::Numbered),
    ("checkbox checked", Kind::Checkbox { checked: true }),
    ("checkbox unchecked", Kind::Checkbox { checked: false }),
];

/// The words for each format, which a span of a block line names.
pub const FORMATS: &[(&str, Formats)] = &[
    ("bold", Formats::BOLD),
    ("italic", Formats::ITALIC),
    ("underline", Formats::UNDERLINE),
    ("strikethrough", Formats::STRIKETHROUGH),
    ("highlight", Formats::HIGHLIGHT),
];

/// A block as a block line writes it: a kind, an indent, text and its spans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLine {
    pub kind: Kind,
    pub indent: Indent,
    pub text: String,
    pub spans: Vec<SpanLine>,
}

/// A span as a block line writes it after the text: its formats, then its start and end in UTF-8 bytes, as in
/// `bold italic 0 to 5`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanLine {
    pub formats: Formats,
    pub start: usize,
    pub end: usize,
}

impl From<&Span> for SpanLine {
    fn from(span: &Span) -> Self {
        Self {
            formats: span.formats,
            start: span.start.get(),
            end: span.end.get(),
        }
    }
}

impl std::fmt::Display for SpanLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (words, format) in FORMATS {
            if self.formats.contains(*format) {
                write!(f, "{words} ")?;
            }
        }
        write!(f, "{} to {}", self.start, self.end)
    }
}

/// The block line that `words` spell, or `None` if they do not start with a kind.
pub fn read_block_line(words: &[Word]) -> Option<Result<BlockLine, String>> {
    let (kind, rest) = match_phrase(KINDS, words)?;
    let mut values = Values::new(rest);
    Some(indent_and_text(kind, &mut values).and_then(|line| values.end().map(|()| line)))
}

/// The words of `kind`.
pub fn kind_words(kind: Kind) -> &'static str {
    KINDS
        .iter()
        .find(|(_, named)| *named == kind)
        .map_or("an unnamed kind", |(words, _)| words)
}

impl std::fmt::Display for BlockLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(kind_words(self.kind))?;
        if self.indent.get() > 0 {
            write!(f, " indent {}", self.indent.get())?;
        }
        write!(f, " {:?}", self.text)?;
        for span in &self.spans {
            write!(f, " {span}")?;
        }
        Ok(())
    }
}

fn indent_and_text(kind: Kind, values: &mut Values) -> Result<BlockLine, String> {
    let depth = if values.next_is("indent") {
        values.exactly("indent")?;
        values.number("an indent from 0 to 8")?
    } else {
        0
    };
    let indent = Indent::new(depth)
        .map_err(|_refused| format!("expected an indent from 0 to 8, but found {depth}"))?;
    let text = values.word("the block's text in quotes")?;
    if !text.quoted {
        return Err(format!(
            "expected the block's text in quotes, but found \"{}\"",
            text.text
        ));
    }
    let mut spans = Vec::new();
    while !values.rest_is_empty() {
        spans.push(span_line(values)?);
    }
    Ok(BlockLine {
        kind,
        indent,
        text: text.text.clone(),
        spans,
    })
}

fn span_line(values: &mut Values) -> Result<SpanLine, String> {
    let mut formats = values.one_of("a format", FORMATS)?;
    while let Ok(format) = values.one_of("a format", FORMATS) {
        formats = formats.with(format);
    }
    let start = values.number("where the span starts, in bytes")?;
    values.exactly("to")?;
    let end = values.number("where the span ends, in bytes")?;
    Ok(SpanLine {
        formats,
        start,
        end,
    })
}

pub fn quoted(values: &mut Values) -> Result<String, String> {
    let text = values.word("text in quotes")?;
    if text.quoted {
        Ok(text.text.clone())
    } else {
        Err(format!(
            "expected text in quotes, but found \"{}\"",
            text.text
        ))
    }
}

pub fn read_expect_note(values: &mut Values) -> Result<Step, String> {
    let note = values.number("a note's number, from 1")?;
    for word in ["modified", "created"] {
        if values.next_is(word) {
            values.exactly(word)?;
            values.exactly("at")?;
            let date = values.word("a date as yyyy-mm-dd")?;
            let time = values.word("a time as hh:mm:ss.mmm")?;
            let time = utc_time(&date.text, &time.text)?;
            return Ok(if word == "created" {
                Step::Expect(Expectation::Saving(SavingExpectation::NoteCreated {
                    note,
                    time,
                }))
            } else {
                Step::Expect(Expectation::Saving(SavingExpectation::NoteModified {
                    note,
                    time,
                }))
            });
        }
    }
    if values.next_is("holds") {
        values.exactly("holds")?;
        let count = values.number("how many blocks")?;
        values.exactly("blocks")?;
        return Ok(Step::Expect(Expectation::NoteBlockCount(note, count)));
    }
    if values.next_is("blocks") {
        values.exactly("blocks")?;
        let mut blocks = Vec::new();
        for line_words in values.rest().split(|word| !word.quoted && word.text == ",") {
            let block = read_block_line(line_words).unwrap_or_else(|| {
                Err(
                    "expected a block line: a kind, an indent if any, and text in quotes"
                        .to_owned(),
                )
            })?;
            blocks.push(block);
        }
        return Ok(Step::Expect(Expectation::NoteBlocks { note, blocks }));
    }
    values.exactly("block")?;
    if !values.next_is("ids") {
        let block = values.number("a block's number in its note, from 1")?;
        values.exactly("drawn")?;
        values.exactly("at")?;
        let y = values.number("a y in pixels")?;
        return Ok(Step::Expect(Expectation::ListDrag(
            ListDragExpectation::NamedBlockTop(BlockName { note, block }, y),
        )));
    }
    values.exactly("ids")?;
    let mut ids = Vec::new();
    for id_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut id_values = Values::new(id_words);
        ids.push(quoted(&mut id_values)?);
        id_values.end()?;
    }
    Ok(Step::Expect(Expectation::NoteBlockIds { note, ids }))
}
