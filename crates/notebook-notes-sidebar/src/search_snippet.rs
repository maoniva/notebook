use notebook_model::SearchHit;

const WORDS_BEFORE: usize = 4;
const WORDS_IN_ALL: usize = 10;
const ELLIPSIS: &str = "…";

/// What a search hit's row shows under its note preview: about ten words around its first found word.
///
/// The words are the hit's block's, four before the word the match starts in, with an ellipsis where words are left
/// out at either end.
#[must_use]
pub fn search_snippet(hit: &SearchHit) -> String {
    let words: Vec<(usize, &str)> = words_with_starts(&hit.text);
    let found_word_start = hit.found_words.first().map_or(0, |range| range.start.get());
    let found_word_place = words
        .iter()
        .rposition(|(start, _)| *start <= found_word_start)
        .unwrap_or(0);
    let first = found_word_place
        .saturating_sub(WORDS_BEFORE)
        .min(words.len().saturating_sub(WORDS_IN_ALL));
    let end = (first + WORDS_IN_ALL).min(words.len());
    let shown: Vec<&str> = words
        .get(first..end)
        .unwrap_or_default()
        .iter()
        .map(|(_, word)| *word)
        .collect();
    let mut snippet = String::new();
    if first > 0 {
        snippet.push_str(ELLIPSIS);
    }
    snippet.push_str(&shown.join(" "));
    if end < words.len() {
        snippet.push_str(ELLIPSIS);
    }
    snippet
}

fn words_with_starts(text: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start = None;
    for (offset, character) in text.char_indices() {
        match (character.is_whitespace(), start) {
            (true, Some(begin)) => {
                words.push((begin, &text[begin..offset]));
                start = None;
            }
            (false, None) => start = Some(offset),
            _ => {}
        }
    }
    if let Some(begin) = start {
        words.push((begin, &text[begin..]));
    }
    words
}
