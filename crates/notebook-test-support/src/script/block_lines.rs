use notebook_model::{Indent, Kind};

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
