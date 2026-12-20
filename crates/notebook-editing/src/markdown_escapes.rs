use notebook_model::{Formats, FragmentBlock, Kind};

/// Finds the characters of a block's text that Markdown would read as marks and not as text.
pub struct MarkdownEscapes<'a> {
    block: &'a FragmentBlock,
    written: &'a str,
    written_start: usize,
}

impl<'a> MarkdownEscapes<'a> {
    /// Looks at `written`, the part of the text of `block` from `written_start` on that is written.
    pub const fn new(block: &'a FragmentBlock, written: &'a str, written_start: usize) -> Self {
        Self {
            block,
            written,
            written_start,
        }
    }

    /// Writes the text from `start` to `end`, in bytes of the written part, at the end of `markdown`.
    pub fn write(&self, start: usize, end: usize, markdown: &mut String) {
        for (place, character) in self.written[start..end].char_indices() {
            if self.is_mark(start + place, character) {
                markdown.push('\\');
            }
            markdown.push(character);
        }
    }

    fn is_mark(&self, at: usize, character: char) -> bool {
        let (before, from) = self.written.split_at(at);
        let after = &from[character.len_utf8()..];
        let (previous, next) = (before.chars().next_back(), after.chars().next());
        match character {
            '\\' | '`' | '*' | '[' | '~' => true,
            '_' => {
                let inside_a_word = [previous, next]
                    .into_iter()
                    .all(|beside| beside.is_some_and(char::is_alphanumeric));
                !inside_a_word || self.format_changes_beside(at, character)
            }
            '=' => {
                [previous, next].contains(&Some('='))
                    || self.is_highlighted(at)
                    || self.format_changes_beside(at, character)
            }
            '<' => next.is_some_and(|next| next.is_ascii_alphabetic() || "/!?".contains(next)),
            '&' => starts_an_entity(after),
            '>' => before.is_empty(),
            '#' => {
                (before.is_empty() && ends_a_mark(after.trim_start_matches('#')))
                    || (self.is_heading() && before.ends_with(BLANKS) && is_only(after, '#'))
            }
            '-' => before.is_empty() && (ends_a_mark(after) || is_only(after, '-')),
            '+' => before.is_empty() && ends_a_mark(after),
            '.' | ')' => !before.is_empty() && is_number(before) && ends_a_mark(after),
            _ => false,
        }
    }

    const fn is_heading(&self) -> bool {
        matches!(self.block.kind(), Kind::LargeHeading | Kind::SmallHeading)
    }

    fn is_highlighted(&self, at: usize) -> bool {
        let in_text = self.written_start + at;
        let spans = self.block.spans();
        spans
            .get(spans.partition_point(|span| span.end.get() <= in_text))
            .is_some_and(|span| {
                span.start.get() <= in_text && span.formats.contains(Formats::HIGHLIGHT)
            })
    }

    fn format_changes_beside(&self, at: usize, character: char) -> bool {
        let start = self.written_start + at;
        let end = start + character.len_utf8();
        let spans = self.block.spans();
        let next_span = spans.partition_point(|span| span.end.get() < start);
        spans[next_span..]
            .iter()
            .take_while(|span| span.start.get() <= end)
            .flat_map(|span| [span.start.get(), span.end.get()])
            .any(|edge| edge == start || edge == end)
    }
}

const BLANKS: [char; 2] = [' ', '\t'];

fn ends_a_mark(after: &str) -> bool {
    after.is_empty() || after.starts_with(BLANKS)
}

fn is_only(text: &str, character: char) -> bool {
    text.chars().all(|other| other == character)
}

fn is_number(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

fn starts_an_entity(after: &str) -> bool {
    let name = after.trim_start_matches(|character: char| {
        character == '#' || character.is_ascii_alphanumeric()
    });
    name.len() < after.len() && name.starts_with(';')
}
