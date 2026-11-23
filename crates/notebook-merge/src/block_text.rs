use notebook_model::{Formats, Span, TextOffset};

use crate::plain_fields::merge_plain;

/// A block's text with the formats of each of its characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedText {
    characters: Vec<(char, Formats)>,
}

/// What merging two versions of a block's text gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextMerge {
    Merged(FormattedText),
    Overlapping,
}

struct Edit<'a> {
    start: usize,
    end: usize,
    inserted: &'a [(char, Formats)],
}

impl Edit<'_> {
    const fn is_empty(&self) -> bool {
        self.start == self.end && self.inserted.is_empty()
    }

    const fn overlaps(&self, other: &Self) -> bool {
        self.start == other.start || (self.start < other.end && other.start < self.end)
    }

    const fn place_of_kept(&self, base_place: usize) -> usize {
        if base_place < self.start {
            base_place
        } else {
            base_place - self.end + self.start + self.inserted.len()
        }
    }
}

impl FormattedText {
    /// The text and spans of a block.
    pub fn new(text: &str, spans: &[Span]) -> Self {
        let characters = text
            .char_indices()
            .map(|(byte, character)| {
                let formats = spans
                    .iter()
                    .find(|span| span.start.get() <= byte && byte < span.end.get())
                    .map_or(Formats::NONE, |span| span.formats);
                (character, formats)
            })
            .collect();
        Self { characters }
    }

    /// No text.
    pub const fn empty() -> Self {
        Self {
            characters: Vec::new(),
        }
    }

    /// The text.
    pub fn text(&self) -> String {
        self.characters
            .iter()
            .map(|&(character, _)| character)
            .collect()
    }

    /// The spans of the text, in canonical form: each run of characters with the same formats, other than none.
    pub fn spans(&self) -> Vec<Span> {
        let text = self.text();
        let mut spans: Vec<Span> = Vec::new();
        let mut byte = 0;
        for &(character, formats) in &self.characters {
            let next = byte + character.len_utf8();
            match spans.last_mut() {
                Some(span) if span.end.get() == byte && span.formats == formats => {
                    span.end = offset(&text, next);
                }
                _ if formats.is_none() => {}
                _ => spans.push(Span {
                    start: offset(&text, byte),
                    end: offset(&text, next),
                    formats,
                }),
            }
            byte = next;
        }
        spans
    }

    fn same_characters(&self, other: &Self) -> bool {
        self.characters.len() == other.characters.len()
            && self
                .characters
                .iter()
                .zip(&other.characters)
                .all(|(one, two)| one.0 == two.0)
    }

    fn edit_from(&self, base: &Self) -> Edit<'_> {
        let ours = &self.characters;
        let theirs = &base.characters;
        let start = ours
            .iter()
            .zip(theirs)
            .take_while(|(one, two)| one.0 == two.0)
            .count();
        let common_end = ours[start..]
            .iter()
            .rev()
            .zip(theirs[start..].iter().rev())
            .take_while(|(one, two)| one.0 == two.0)
            .count();
        Edit {
            start,
            end: theirs.len() - common_end,
            inserted: &ours[start..ours.len() - common_end],
        }
    }
}

fn offset(text: &str, byte: usize) -> TextOffset {
    TextOffset::new(text, byte).unwrap_or_else(|_| TextOffset::end_of(text))
}

/// Merges `local` and `remote`, the server's, three ways against `base`.
pub fn merge_text(
    base: &FormattedText,
    local: &FormattedText,
    remote: &FormattedText,
) -> TextMerge {
    if local.same_characters(remote) {
        return TextMerge::Merged(same_text_merged(base, local, remote));
    }
    let sides = Sides {
        base,
        local,
        remote,
        local_edit: local.edit_from(base),
        remote_edit: remote.edit_from(base),
    };
    if !sides.local_edit.is_empty()
        && !sides.remote_edit.is_empty()
        && sides.local_edit.overlaps(&sides.remote_edit)
    {
        return TextMerge::Overlapping;
    }
    TextMerge::Merged(sides.both_applied())
}

struct Sides<'a> {
    base: &'a FormattedText,
    local: &'a FormattedText,
    remote: &'a FormattedText,
    local_edit: Edit<'a>,
    remote_edit: Edit<'a>,
}

impl Sides<'_> {
    fn both_applied(&self) -> FormattedText {
        let mut edits = [&self.local_edit, &self.remote_edit];
        edits.sort_by_key(|edit| edit.start);
        let mut characters = Vec::new();
        let mut place = 0;
        for edit in edits.into_iter().filter(|edit| !edit.is_empty()) {
            characters.extend((place..edit.start).map(|place| self.kept_character(place)));
            characters.extend_from_slice(edit.inserted);
            place = edit.end;
        }
        let end = self.base.characters.len();
        characters.extend((place..end).map(|place| self.kept_character(place)));
        FormattedText { characters }
    }

    fn kept_character(&self, place: usize) -> (char, Formats) {
        let (character, base_formats) = self.base.characters[place];
        let local_formats = self.local.characters[self.local_edit.place_of_kept(place)].1;
        let remote_formats = self.remote.characters[self.remote_edit.place_of_kept(place)].1;
        (
            character,
            merge_formats(Some(base_formats), local_formats, remote_formats),
        )
    }
}

fn same_text_merged(
    base: &FormattedText,
    local: &FormattedText,
    remote: &FormattedText,
) -> FormattedText {
    let edit = local.edit_from(base);
    let characters = local
        .characters
        .iter()
        .zip(&remote.characters)
        .enumerate()
        .map(
            |(place, (&(character, local_formats), &(_, remote_formats)))| {
                let in_base = if place < edit.start {
                    Some(place)
                } else if place >= edit.start + edit.inserted.len() {
                    Some(place - edit.start - edit.inserted.len() + edit.end)
                } else {
                    None
                };
                let base_formats = in_base.map(|place| base.characters[place].1);
                (
                    character,
                    merge_formats(base_formats, local_formats, remote_formats),
                )
            },
        )
        .collect();
    FormattedText { characters }
}

fn merge_formats(base: Option<Formats>, local: Formats, remote: Formats) -> Formats {
    let bits = (0..5).fold(0, |bits, bit| {
        let of = |formats: Formats| formats.bits() & (1 << bit);
        bits | merge_plain(base.map(of).as_ref(), &of(local), &of(remote))
    });
    Formats::from_bits(bits).unwrap_or(remote)
}
