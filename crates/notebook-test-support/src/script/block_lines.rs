use notebook_model::{Indent, Kind};

use crate::script::launch_time::utc_time;
use crate::script::steps::Step;
use crate::script::words::{Values, Word, match_phrase};

/// The words for each kind, which start a block line.
pub const KINDS: &[(&str, Kind)] = &[
    ("body", Kind::Body),
    ("large heading", Kind::LargeHeading),
    ("small heading", Kind::SmallHeading),
    ("bullet", Kind::Bullet),
    ("numbered", Kind::Numbered),
    ("checkbox checked", Kind::Task { done: true }),
    ("checkbox unchecked", Kind::Task { done: false }),
];

/// A block as a block line writes it: a kind, an indent and text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockLine {
    pub kind: Kind,
    pub indent: Indent,
    pub text: String,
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
        write!(f, " {:?}", self.text)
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
    Ok(BlockLine {
        kind,
        indent,
        text: text.text.clone(),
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
                Step::ExpectNoteCreated { note, time }
            } else {
                Step::ExpectNoteModified { note, time }
            });
        }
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
        return Ok(Step::ExpectNoteBlocks { note, blocks });
    }
    values.exactly("block")?;
    values.exactly("ids")?;
    let mut ids = Vec::new();
    for id_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut id_values = Values::new(id_words);
        ids.push(quoted(&mut id_values)?);
        id_values.end()?;
    }
    Ok(Step::ExpectNoteBlockIds { note, ids })
}
