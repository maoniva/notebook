use std::ops::Range;

use host_contract::PlatformReplacement;

const OPENING_BRACKETS: &[char] = &['(', '[', '{'];
const CLOSING_BRACKETS: &[char] = &[')', ']', '}'];
const LINE_BREAKS: &[char] = &['\n', '\r', '\u{2028}', '\u{2029}'];
const QUOTES: &[char] = &['"', '\'', '“', '”', '‘', '’', '«', '»'];
const CLOSING_MARKS_BESIDE_QUOTES: &[char] =
    &['.', ',', ':', ';', '!', '?', ')', ']', '}', '\u{2026}'];
const DASHES: &[char] = &['-', '–', '—'];
const SENTENCE_ENDS: &[char] = &['.', '!', '?'];
const APOSTROPHES: &[char] = &['\'', '’'];
const MARKS_WITHIN_A_WORD: &[char] = &['\'', '’', '-'];

/// What the platform's checker would put in place of parts of a text, over the whole of it.
///
/// Each range is UTF-8 byte offsets into the text. Those of a kind whose switch is off are left out by the host that
/// asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckerReplacements {
    /// The person's own text replacements.
    pub text_replacements: Vec<PlatformReplacement>,
    /// The spelling the checker is sure of, for each misspelled word.
    pub corrected_words: Vec<PlatformReplacement>,
    /// Smart quotes, dashes and ellipses.
    pub punctuation: Vec<PlatformReplacement>,
    /// "I" for each "i" that the language of the text writes with a capital.
    pub capitals_for_i: Vec<PlatformReplacement>,
}

/// Which replacements that no checker makes the host makes itself: capitals as the app asked for them, and full stops
/// by the platform's own switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TypingSwitches {
    /// A capital for the first word of a sentence.
    pub capitals: bool,
    /// A full stop for two spaces.
    pub full_stops: bool,
}

/// "I" for the "i" that starts `word`, which lies at `at` of its text, when the checker's `corrected` has that capital.
///
/// The word is "i" itself, or "i" before an apostrophe, as in "i'm".
/// The letter alone is replaced, since the checker also gives the word the apostrophe its own switch asks for.
#[must_use]
pub fn capital_for_i(word: &str, at: usize, corrected: &str) -> Option<PlatformReplacement> {
    let after = word.strip_prefix('i')?;
    let is_the_word = after.is_empty() || after.starts_with(APOSTROPHES);
    let gets_the_capital = corrected.strip_prefix('I').is_some_and(|corrected_after| {
        corrected_after.replace(APOSTROPHES, "'") == after.replace(APOSTROPHES, "'")
    });
    (is_the_word && gets_the_capital).then(|| PlatformReplacement {
        range: at..at + 1,
        text: "I".to_owned(),
    })
}

/// "I" for each word "i" of `text` as English writes it, alone or before an apostrophe, for a host whose checker gives
/// none.
#[must_use]
pub fn capitals_for_each_i(text: &str) -> Vec<PlatformReplacement> {
    runs_between_spaces(text)
        .into_iter()
        .filter_map(|run| english_capital_for_i(text, &run))
        .collect()
}

fn english_capital_for_i(text: &str, run: &Range<usize>) -> Option<PlatformReplacement> {
    let word = within_marks(text, run);
    let after = text[word.clone()].strip_prefix('i')?;
    capital_for_i(&text[word.clone()], word.start, &format!("I{after}"))
}

/// The capital at a sentence's start alone, among the text just typed, `replaceable` of `text`, for a host whose
/// keyboard makes every other replacement. An "i" that starts a sentence gets it in any language.
#[must_use]
pub fn capital_at_sentence_start(
    text: &str,
    replaceable: &Range<usize>,
) -> Vec<PlatformReplacement> {
    let from_checker = CheckerReplacements {
        capitals_for_i: runs_between_spaces(text)
            .into_iter()
            .filter(|run| starts_a_sentence(text, run))
            .filter_map(|run| english_capital_for_i(text, &run))
            .collect(),
        ..CheckerReplacements::default()
    };
    let switches = TypingSwitches {
        capitals: true,
        full_stops: false,
    };
    typed_text_replacements(text, replaceable, from_checker, switches)
}

fn runs_between_spaces(text: &str) -> Vec<Range<usize>> {
    stretches_of_characters(text, |character| !character.is_whitespace())
}

/// What the platform puts in place of the text just typed, `replaceable` of `text`, in order and not overlapping.
///
/// That is what `from_checker` holds there, the capital at a sentence's start and the full stop for two spaces.
/// What the checker would put in with a line break is left out, since a block holds none. A text replacement wins over
/// everything else on the same word. The capital goes over a corrected word, in one replacement with it.
#[must_use]
pub fn typed_text_replacements(
    text: &str,
    replaceable: &Range<usize>,
    from_checker: CheckerReplacements,
    switches: TypingSwitches,
) -> Vec<PlatformReplacement> {
    let mut kept: Vec<PlatformReplacement> = Vec::new();
    let CheckerReplacements {
        text_replacements,
        corrected_words,
        punctuation,
        capitals_for_i,
    } = from_checker;
    let capitals_for_i = capitals_for_i
        .into_iter()
        .filter(|capital| !is_one_letter_in_brackets(text, &capital.range));
    keep_where_no_other_is(&mut kept, text_replacements, replaceable);
    let places_of_text_replacements: Vec<Range<usize>> =
        kept.iter().map(|made| made.range.clone()).collect();
    keep_where_no_other_is(&mut kept, corrected_words, replaceable);
    keep_where_no_other_is(&mut kept, punctuation, replaceable);
    keep_where_no_other_is(&mut kept, capitals_for_i, replaceable);
    if switches.capitals {
        kept.sort_by_key(|made| made.range.start);
        for run in runs_between_spaces(text)
            .into_iter()
            .filter(|run| overlap(run, replaceable))
        {
            if !overlaps_any(&run, &places_of_text_replacements) && starts_a_sentence(text, &run) {
                put_capital(text, &run, replaceable, &mut kept);
            }
        }
    }
    if switches.full_stops {
        kept.extend(full_stop_for_two_spaces(text, replaceable));
    }
    kept.sort_by_key(|made| made.range.start);
    kept
}

fn keep_where_no_other_is(
    kept: &mut Vec<PlatformReplacement>,
    offered: impl IntoIterator<Item = PlatformReplacement>,
    replaceable: &Range<usize>,
) {
    for made in offered {
        let is_free = kept.iter().all(|other| !overlap(&made.range, &other.range));
        if lies_in(&made.range, replaceable) && is_free && !made.text.contains(LINE_BREAKS) {
            kept.push(made);
        }
    }
}

const fn lies_in(range: &Range<usize>, whole: &Range<usize>) -> bool {
    whole.start <= range.start && range.end <= whole.end
}

const fn overlap(one: &Range<usize>, other: &Range<usize>) -> bool {
    one.start < other.end && other.start < one.end
}

fn overlaps_any(range: &Range<usize>, places: &[Range<usize>]) -> bool {
    places.iter().any(|place| overlap(range, place))
}

fn is_one_letter_in_brackets(text: &str, letter: &Range<usize>) -> bool {
    text[letter.clone()].chars().count() == 1
        && text[..letter.start].ends_with(OPENING_BRACKETS)
        && text[letter.end..].starts_with(CLOSING_BRACKETS)
}

/// The longest stretches of `text` that hold only characters `is_in_a_stretch` is true for, in order.
pub fn stretches_of_characters(
    text: &str,
    is_in_a_stretch: impl Fn(char) -> bool,
) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let mut start = None;
    for (at, character) in text.char_indices() {
        if is_in_a_stretch(character) {
            start.get_or_insert(at);
        } else if let Some(start) = start.take() {
            runs.push(start..at);
        }
    }
    runs.extend(start.map(|start| start..text.len()));
    runs
}

fn starts_a_sentence(text: &str, run: &Range<usize>) -> bool {
    text[..run.start]
        .split_whitespace()
        .next_back()
        .is_none_or(ends_a_sentence)
}

fn ends_a_sentence(run: &str) -> bool {
    let run =
        run.trim_end_matches(|mark| QUOTES.contains(&mark) || CLOSING_BRACKETS.contains(&mark));
    if !run.ends_with(SENTENCE_ENDS) {
        return false;
    }
    let Some(before_full_stop) = run.strip_suffix('.') else {
        return true;
    };
    let word = before_full_stop.trim_start_matches(is_opening_mark);
    let mut characters = word.chars();
    let is_one_letter =
        characters.next().is_some_and(char::is_alphabetic) && characters.next().is_none();
    !is_one_letter && !before_full_stop.contains('.')
}

fn put_capital(
    text: &str,
    run: &Range<usize>,
    replaceable: &Range<usize>,
    kept: &mut Vec<PlatformReplacement>,
) {
    let word = within_marks(text, run);
    if !lies_in(&word, replaceable) || is_one_letter_in_brackets(text, &word) {
        return;
    }
    let mut written = text[word.clone()].to_owned();
    for made in kept.iter().rev().filter(|made| lies_in(&made.range, &word)) {
        let within = made.range.start - word.start..made.range.end - word.start;
        written.replace_range(within, &made.text);
    }
    if written.split_whitespace().next().is_some_and(is_plain_word) {
        kept.retain(|made| !lies_in(&made.range, &word));
        kept.push(PlatformReplacement {
            range: word,
            text: with_capital(&written),
        });
    }
}

fn within_marks(text: &str, run: &Range<usize>) -> Range<usize> {
    let run_text = &text[run.clone()];
    let opened = run_text.trim_start_matches(is_opening_mark);
    let start = run.end - opened.len();
    let closed = opened.trim_end_matches(|mark| {
        QUOTES.contains(&mark) || CLOSING_MARKS_BESIDE_QUOTES.contains(&mark)
    });
    start..start + closed.len()
}

fn is_plain_word(word: &str) -> bool {
    let is_plain = word.starts_with(char::is_lowercase)
        && word.ends_with(char::is_lowercase)
        && word
            .chars()
            .all(|character| character.is_lowercase() || MARKS_WITHIN_A_WORD.contains(&character));
    is_plain && word != "i" && with_capital(word) != word
}

fn is_opening_mark(character: char) -> bool {
    OPENING_BRACKETS.contains(&character) || QUOTES.contains(&character)
}

fn with_capital(word: &str) -> String {
    let mut characters = word.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

fn closes_a_quotation_open_before(text_to_quote: &str) -> bool {
    let mut marks = text_to_quote.chars();
    let last = marks.next_back();
    let count = |mark| marks.clone().filter(|character| *character == mark).count();
    match last {
        Some('"') => count('"') % 2 == 1,
        Some('”') => count('“') > count('”'),
        Some('’') => count('‘') > count('’'),
        Some('»') => count('«') > count('»'),
        _ => false,
    }
}

fn opens_a_quotation(text_to_quote: &str) -> bool {
    if closes_a_quotation_open_before(text_to_quote) {
        return false;
    }
    let before_quotes = text_to_quote.trim_end_matches(QUOTES);
    before_quotes.is_empty()
        || before_quotes.ends_with(char::is_whitespace)
        || before_quotes.ends_with(OPENING_BRACKETS)
        || before_quotes.ends_with(DASHES)
}

fn full_stop_for_two_spaces(text: &str, replaceable: &Range<usize>) -> Option<PlatformReplacement> {
    let before = text[..replaceable.end].strip_suffix("  ")?;
    let ends_a_word = before.ends_with(|character: char| {
        character.is_alphanumeric()
            || CLOSING_BRACKETS.contains(&character)
            || (QUOTES.contains(&character) && !opens_a_quotation(before))
    });
    (ends_a_word && replaceable.start <= before.len()).then(|| PlatformReplacement {
        range: before.len()..replaceable.end,
        text: ". ".to_owned(),
    })
}
