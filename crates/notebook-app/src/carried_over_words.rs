use std::ops::Range;

/// The words of `before`, given as ranges, that still stand in `after` with no change to them or beside them, as ranges
/// of `after`: each lies wholly in the start or in the end the two texts have in common.
pub fn carried_over(words: &[Range<usize>], before: &str, after: &str) -> Vec<Range<usize>> {
    if before == after {
        return words.to_vec();
    }
    let shorter = before.len().min(after.len());
    let common_start = common_length(before.bytes(), after.bytes()).min(shorter);
    let common_end = common_length(before.bytes().rev(), after.bytes().rev());
    let common_end = common_end.min(shorter - common_start);
    let end_begins = before.len() - common_end;
    words
        .iter()
        .filter_map(|word| {
            if word.end < common_start {
                return Some(word.clone());
            }
            let moved = |offset: usize| offset - end_begins + after.len() - common_end;
            (word.start > end_begins).then(|| moved(word.start)..moved(word.end))
        })
        .collect()
}

fn common_length(before: impl Iterator<Item = u8>, after: impl Iterator<Item = u8>) -> usize {
    before
        .zip(after)
        .take_while(|(one, other)| one == other)
        .count()
}
