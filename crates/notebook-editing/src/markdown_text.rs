use std::cmp::Reverse;

use notebook_model::{Formats, FragmentBlock};

use crate::markdown_escapes::MarkdownEscapes;
use crate::markdown_marks::MarkedText;

const OUTERMOST_FIRST: [Formats; 5] = [
    Formats::UNDERLINE,
    Formats::HIGHLIGHT,
    Formats::STRIKETHROUGH,
    Formats::BOLD,
    Formats::ITALIC,
];

/// The text of `block` and its formats as Markdown, without what its kind starts with.
pub fn markdown_text(block: &FragmentBlock) -> String {
    let written = block.text().trim();
    let written_start = block.text().len() - block.text().trim_start().len();
    let escapes = MarkdownEscapes::new(block, written, written_start);
    let words = words_of(block, written, written_start);
    let mut marked = MarkedText::default();
    let mut written_to = 0;
    for (word, last_words) in words.iter().zip(last_words_of(&words)) {
        marked.close_all_but(word.carried_on);
        marked.write(|markdown| escapes.write(written_to, word.start, markdown));
        let mut opening: Vec<(Formats, usize)> = OUTERMOST_FIRST
            .into_iter()
            .zip(last_words)
            .filter(|(format, _)| word.formats.contains(*format) && !marked.has_open(*format))
            .collect();
        opening.sort_by_key(|(_, last_word)| Reverse(*last_word));
        for (format, _) in opening {
            marked.open(format);
        }
        marked.write(|markdown| escapes.write(word.start, word.end, markdown));
        written_to = word.end;
    }
    marked.close_all_but(Formats::NONE);
    marked.into_markdown()
}

/// A stretch of text with no whitespace in it and the same formats throughout.
struct Word {
    start: usize,
    end: usize,
    formats: Formats,
    carried_on: Formats,
}

fn words_of(block: &FragmentBlock, written: &str, written_start: usize) -> Vec<Word> {
    let mut spans = block.spans().iter().peekable();
    let mut words: Vec<Word> = Vec::new();
    let mut formats_of_space: Option<Formats> = None;
    for (start, character) in written.char_indices() {
        let in_text = written_start + start;
        while spans.next_if(|span| span.end.get() <= in_text).is_some() {}
        let formats = spans
            .peek()
            .filter(|span| span.start.get() <= in_text)
            .map_or(Formats::NONE, |span| span.formats);
        if character.is_whitespace() {
            formats_of_space =
                Some(formats_of_space.map_or(formats, |of_space| of_space.shared_with(formats)));
            continue;
        }
        let end = start + character.len_utf8();
        let of_space = formats_of_space.take();
        match words.last_mut() {
            Some(word) if of_space.is_none() && word.formats == formats => word.end = end,
            last => {
                let carried_on = last.map_or(Formats::NONE, |word| {
                    let shared = word.formats.shared_with(formats);
                    of_space.map_or(shared, |of_space| shared.shared_with(of_space))
                });
                words.push(Word {
                    start,
                    end,
                    formats,
                    carried_on,
                });
            }
        }
    }
    words
}

fn last_words_of(words: &[Word]) -> Vec<[usize; OUTERMOST_FIRST.len()]> {
    let mut last_words = vec![[0; OUTERMOST_FIRST.len()]; words.len()];
    let mut carried_on = Formats::NONE;
    for (place, word) in words.iter().enumerate().rev() {
        for (number, format) in OUTERMOST_FIRST.into_iter().enumerate() {
            last_words[place][number] = if carried_on.contains(format) {
                last_words[place + 1][number]
            } else {
                place
            };
        }
        carried_on = word.carried_on;
    }
    last_words
}
