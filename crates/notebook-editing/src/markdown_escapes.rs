use notebook_model::Formats;

use crate::written_text::WrittenText;

/// Finds the characters of a block's text that Markdown would read as marks and not as text.
pub struct MarkdownEscapes<'a> {
    written: &'a WrittenText<'a>,
}

impl<'a> MarkdownEscapes<'a> {
    pub const fn new(written: &'a WrittenText<'a>) -> Self {
        Self { written }
    }

    /// Writes the text from `start` to `end`, at the end of `markdown`.
    pub fn write(&self, start: usize, end: usize, markdown: &mut String) {
        for (place, character) in self.written.text()[start..end].char_indices() {
            if self.is_mark(start + place, character) {
                markdown.push('\\');
            }
            markdown.push(character);
        }
    }

    fn is_mark(&self, at: usize, character: char) -> bool {
        let (before, from) = self.written.text().split_at(at);
        let after = &from[character.len_utf8()..];
        let (previous, next) = (before.chars().next_back(), after.chars().next());
        match character {
            '\\' | '`' | '*' | '[' | '~' => true,
            '_' => {
                let inside_a_word = [previous, next]
                    .into_iter()
                    .all(|beside| beside.is_some_and(char::is_alphanumeric));
                !inside_a_word || self.format_changes_beside(at)
            }
            '=' => {
                [previous, next].contains(&Some('='))
                    || self.written.formats_at(at).contains(Formats::HIGHLIGHT)
                    || self.format_changes_beside(at)
            }
            '<' => next.is_some_and(|next| next.is_ascii_alphabetic() || "/!?".contains(next)),
            '&' => starts_an_entity(after),
            '>' => before.is_empty(),
            '#' => {
                (before.is_empty() && ends_a_mark(after.trim_start_matches('#')))
                    || (self.written.is_heading()
                        && before.ends_with(BLANKS)
                        && is_only(after, &['#']))
            }
            '-' => before.is_empty() && (ends_a_mark(after) || is_only(after, &['-', ' ', '\t'])),
            '+' => before.is_empty() && ends_a_mark(after),
            '.' | ')' => !before.is_empty() && is_number(before) && ends_a_mark(after),
            _ => false,
        }
    }

    fn format_changes_beside(&self, at: usize) -> bool {
        let (before, from) = self.written.text().split_at(at);
        let formats = self.written.formats_at(at);
        let mut characters = from.char_indices();
        characters.next();
        before
            .char_indices()
            .next_back()
            .map(|(place, _)| place)
            .into_iter()
            .chain(characters.next().map(|(place, _)| at + place))
            .any(|beside| self.written.formats_at(beside) != formats)
    }
}

const BLANKS: [char; 2] = [' ', '\t'];

fn ends_a_mark(after: &str) -> bool {
    after.is_empty() || after.starts_with(BLANKS)
}

fn is_only(text: &str, characters: &[char]) -> bool {
    text.chars()
        .all(|character| characters.contains(&character))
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
