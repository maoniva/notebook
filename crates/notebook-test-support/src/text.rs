use notebook_model::{Formats, Span, TextOffset};

use crate::random::SeededNumbers;

const WORDS: [&str; 64] = [
    "the",
    "a",
    "note",
    "notebook",
    "morning",
    "evening",
    "garden",
    "letter",
    "river",
    "window",
    "kitchen",
    "train",
    "quiet",
    "bright",
    "slow",
    "early",
    "late",
    "small",
    "large",
    "warm",
    "cold",
    "green",
    "old",
    "new",
    "and",
    "but",
    "with",
    "without",
    "under",
    "over",
    "through",
    "before",
    "after",
    "while",
    "wrote",
    "read",
    "walked",
    "found",
    "kept",
    "left",
    "made",
    "remembered",
    "planned",
    "finished",
    "started",
    "forgot",
    "café",
    "naïve",
    "façade",
    "über",
    "señor",
    "déjà",
    "vu",
    "rendezvous",
    "piñata",
    "crème",
    "brûlée",
    "smörgåsbord",
    "jalapeño",
    "fiancée",
    "coöperate",
    "résumé",
    "Zoë",
    "—",
];

/// A block's text and its spans, made up from seeded numbers.
pub struct MadeUpText {
    pub text: String,
    pub spans: Vec<Span>,
}

/// Makes up the text of one block of `word_count` words, with formats on some of the words.
///
/// Each span covers whole words and spans are kept apart by at least a space, so they are always in canonical form.
pub fn made_up_text(numbers: &mut SeededNumbers, word_count: u32) -> MadeUpText {
    let mut text = String::new();
    let mut span_marks: Vec<(usize, usize, Formats)> = Vec::new();
    let mut open_span: Option<(usize, u32, Formats)> = None;
    for word_index in 0..word_count {
        if word_index > 0 {
            text.push(' ');
        }
        let word_start = text.len();
        let word = WORDS[numbers.number_from(0, 63) as usize];
        if word_index == 0 {
            push_capitalised(&mut text, word);
        } else {
            text.push_str(word);
        }
        if word_index + 1 == word_count {
            text.push('.');
        }
        open_span = match open_span {
            None if numbers.chance(1, 10) => {
                Some((word_start, numbers.number_from(1, 3), any_formats(numbers)))
            }
            None => None,
            Some(span) => Some(span),
        };
        if let Some((start, words_left, formats)) = open_span {
            if words_left == 1 {
                span_marks.push((start, text.len(), formats));
                open_span = None;
            } else {
                open_span = Some((start, words_left - 1, formats));
            }
        }
    }
    if let Some((start, _, formats)) = open_span {
        span_marks.push((start, text.len(), formats));
    }
    let spans = spans_in(&text, &span_marks);
    MadeUpText { text, spans }
}

/// Makes up the text of a section break: one of the four texts that make a body block one.
pub fn made_up_section_break(numbers: &mut SeededNumbers) -> MadeUpText {
    const SECTION_BREAK_TEXTS: [&str; 4] = ["***", "...", "•••", "…"];
    MadeUpText {
        text: SECTION_BREAK_TEXTS[numbers.number_from(0, 3) as usize].to_owned(),
        spans: Vec::new(),
    }
}

fn push_capitalised(text: &mut String, word: &str) {
    let mut characters = word.chars();
    if let Some(first) = characters.next() {
        text.extend(first.to_uppercase());
        text.push_str(characters.as_str());
    }
}

fn any_formats(numbers: &mut SeededNumbers) -> Formats {
    let bits = u8::try_from(numbers.number_from(1, 31)).expect("a number below 32");
    Formats::from_bits(bits).expect("every bit below 32 names a format")
}

fn spans_in(text: &str, span_marks: &[(usize, usize, Formats)]) -> Vec<Span> {
    let offset = |byte| TextOffset::new(text, byte).expect("a span is on word boundaries");
    span_marks
        .iter()
        .map(|&(start, end, formats)| Span {
            start: offset(start),
            end: offset(end),
            formats,
        })
        .collect()
}
