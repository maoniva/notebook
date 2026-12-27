use std::ops::Range;

/// The languages of `available`, as the platform's checker names them, that a person who prefers `preferred` writes in,
/// in the person's order and each once.
///
/// The person's languages are named as in `en-US` and the checker's as in `en_US`. A language the checker has for
/// another region alone is checked as that region writes it, the first the checker names. One it has for no region is
/// left out.
#[must_use]
pub fn languages_checked(preferred: &[String], available: &[String]) -> Vec<String> {
    let mut languages: Vec<String> = Vec::new();
    for language in preferred {
        let of_its_region = available
            .iter()
            .find(|named| named.replace('_', "-") == *language);
        let named = of_its_region.or_else(|| {
            available
                .iter()
                .find(|named| without_region(named) == without_region(language))
        });
        if let Some(named) = named.filter(|named| !languages.contains(named)) {
            languages.push(named.clone());
        }
    }
    languages
}

fn without_region(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or(language)
}

/// The words misspelled in every language a text was checked in, `found` having those of each, but for those in one of
/// the `links` of the text.
///
/// Every range is UTF-8 byte offsets into the text, in order and not overlapping.
#[must_use]
pub fn misspelled_in_every_language(
    found: &[Vec<Range<usize>>],
    links: &[Range<usize>],
) -> Vec<Range<usize>> {
    let Some((first, others)) = found.split_first() else {
        return Vec::new();
    };
    first
        .iter()
        .filter(|word| !touches_any(word, links))
        .filter(|word| others.iter().all(|found| touches_any(word, found)))
        .cloned()
        .collect()
}

/// The spellings suggested for one word in several languages, `suggested` having those of each, the best first.
///
/// They are the best of each language in the languages' order, then the second of each, and so on, each spelling once.
#[must_use]
pub fn spellings_in_turn(suggested: &[Vec<String>]) -> Vec<String> {
    let most = suggested.iter().map(Vec::len).max().unwrap_or(0);
    let mut spellings: Vec<String> = Vec::new();
    for spelling in (0..most).flat_map(|place| suggested.iter().filter_map(move |of| of.get(place)))
    {
        if !spellings.contains(spelling) {
            spellings.push(spelling.clone());
        }
    }
    spellings
}

fn touches_any(word: &Range<usize>, ranges: &[Range<usize>]) -> bool {
    ranges
        .iter()
        .any(|range| range.start < word.end && word.start < range.end)
}
