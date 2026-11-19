use std::ops::Range;

use crate::text::{Document, Splice};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub checked: Option<String>,
    pub ranges: Vec<Range<usize>>,
    pub fresh: bool,
}

#[derive(Debug, Default)]
pub struct Spelling {
    entries: Vec<Entry>,
}

pub fn utf16_to_bytes(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let mut unit = 0;
    let mut start = None;
    for (byte, character) in text.char_indices().chain(std::iter::once((text.len(), '\0'))) {
        if unit == range.start && start.is_none() {
            start = Some(byte);
        }
        if unit == range.end {
            return start.map(|start| start..byte);
        }
        unit += character.len_utf16();
    }
    None
}

fn common_prefix(a: &str, b: &str) -> usize {
    a.char_indices()
        .zip(b.chars())
        .find(|((_, left), right)| left != right)
        .map_or(a.len().min(b.len()), |((byte, _), _)| byte)
        .min(b.len())
}

fn common_suffix(a: &str, b: &str, limit: usize) -> usize {
    let mut length = 0;
    for (left, right) in a.chars().rev().zip(b.chars().rev()) {
        if left != right || length + left.len_utf8() > limit {
            break;
        }
        length += left.len_utf8();
    }
    length
}

fn carried(old: &Entry, text: &str, head: bool, tail: bool) -> Vec<Range<usize>> {
    let Some(before) = old.checked.as_deref() else {
        return Vec::new();
    };
    let prefix = if head { common_prefix(before, text) } else { 0 };
    let room = before.len().min(text.len()) - prefix;
    let suffix = if tail { common_suffix(before, text, room) } else { 0 };
    let kept_from = before.len() - suffix;
    let shift = text.len() as isize - before.len() as isize;
    let moved = |at: usize| (at as isize + shift) as usize;
    old.ranges
        .iter()
        .filter_map(|range| match () {
            _ if head && range.end < prefix => Some(range.clone()),
            _ if tail && range.start > kept_from => Some(moved(range.start)..moved(range.end)),
            _ => None,
        })
        .collect()
}

impl Spelling {
    pub fn new(paragraphs: usize) -> Self {
        Self {
            entries: vec![Entry::default(); paragraphs],
        }
    }

    pub fn entry(&self, paragraph: usize) -> Option<&Entry> {
        self.entries.get(paragraph)
    }

    pub fn ranges(&self, paragraph: usize) -> &[Range<usize>] {
        self.entries.get(paragraph).map_or(&[], |entry| &entry.ranges)
    }

    pub fn is_fresh(&self, paragraph: usize) -> bool {
        self.entries.get(paragraph).is_some_and(|entry| entry.fresh)
    }

    pub fn set(&mut self, paragraph: usize, text: &str, utf16: &[Range<usize>]) -> bool {
        let Some(entry) = self.entries.get_mut(paragraph) else {
            return false;
        };
        let ranges: Vec<Range<usize>> = utf16.iter().filter_map(|range| utf16_to_bytes(text, range.clone())).collect();
        let changed = entry.ranges != ranges;
        *entry = Entry {
            checked: Some(text.to_owned()),
            ranges,
            fresh: true,
        };
        changed
    }

    pub fn splice(&mut self, splice: Splice, document: &Document) {
        let Splice { first, removed, inserted } = splice;
        let old: Vec<Entry> = self.entries.drain(first..first + removed).collect();
        let last = first + inserted - 1;
        let fresh: Vec<Entry> = (first..first + inserted)
            .map(|index| {
                let text = &document.paragraphs()[index].text;
                let mut ranges = Vec::new();
                let mut known = false;
                if let Some(entry) = old.first().filter(|entry| index == first && entry.checked.is_some()) {
                    known = true;
                    let both = index == last && old.len() == 1;
                    ranges.extend(carried(entry, text, true, both));
                }
                if let Some(entry) = old.last().filter(|entry| index == last && entry.checked.is_some() && (index != first || old.len() > 1)) {
                    known = true;
                    ranges.extend(carried(entry, text, false, true));
                }
                ranges.sort_by_key(|range| range.start);
                ranges.dedup();
                Entry {
                    checked: known.then(|| text.clone()),
                    ranges,
                    fresh: false,
                }
            })
            .collect();
        self.entries.splice(first..first, fresh);
    }
}

#[cfg(test)]
mod tests;
