use std::ops::Range;

use unicode_segmentation::GraphemeCursor;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paragraph {
    pub text: String,
    pub bold: Vec<Range<usize>>,
}

impl Paragraph {
    pub fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            bold: Vec::new(),
        }
    }

    pub fn bold(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            bold: vec![0..text.len()],
        }
    }

    fn utf16_len(&self) -> usize {
        self.text.encode_utf16().count()
    }

    pub fn is_bold_at(&self, byte: usize) -> bool {
        self.bold.iter().any(|run| run.contains(&byte))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fragment {
    pub paragraphs: Vec<Paragraph>,
}

impl Fragment {
    pub fn plain(text: &str) -> Self {
        Self {
            paragraphs: text.split(PARAGRAPH_SEPARATOR).map(Paragraph::plain).collect(),
        }
    }

    pub fn utf16_len(&self) -> usize {
        self.paragraphs.iter().map(Paragraph::utf16_len).sum::<usize>() + self.paragraphs.len() - 1
    }

    pub fn emboldened(mut self, bold: bool) -> Self {
        for paragraph in &mut self.paragraphs {
            paragraph.bold = match bold && !paragraph.text.is_empty() {
                true => vec![0..paragraph.text.len()],
                false => Vec::new(),
            };
        }
        self
    }

    pub fn is_bold(&self) -> bool {
        self.paragraphs
            .iter()
            .filter(|paragraph| !paragraph.text.is_empty())
            .all(|paragraph| paragraph.bold.first() == Some(&(0..paragraph.text.len())))
    }

    pub fn text(&self) -> String {
        let texts: Vec<&str> = self.paragraphs.iter().map(|paragraph| paragraph.text.as_str()).collect();
        texts.join("\n")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub focus: usize,
    pub upstream: bool,
}

impl Selection {
    pub fn caret(offset: usize) -> Self {
        Self {
            anchor: offset,
            focus: offset,
            upstream: false,
        }
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub paragraph: usize,
    pub byte: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splice {
    pub first: usize,
    pub removed: usize,
    pub inserted: usize,
}

impl Splice {
    pub fn remap(&self, index: usize) -> Option<usize> {
        match index {
            index if index < self.first => Some(index),
            index if index < self.first + self.removed => None,
            index => Some(index - self.removed + self.inserted),
        }
    }
}

#[derive(Debug, Default)]
pub struct Document {
    paragraphs: Vec<Paragraph>,
    starts: Vec<usize>,
    pub selection: Selection,
    pub marked: Option<Range<usize>>,
    pub typing_bold: Option<bool>,
}

pub const PARAGRAPH_SEPARATOR: char = '\n';

impl Document {
    pub fn new(mut paragraphs: Vec<Paragraph>) -> Self {
        if paragraphs.is_empty() {
            paragraphs.push(Paragraph::default());
        }
        let mut document = Self {
            paragraphs,
            starts: Vec::new(),
            selection: Selection::default(),
            marked: None,
            typing_bold: None,
        };
        document.recount_from(0);
        document
    }

    pub fn paragraphs(&self) -> &[Paragraph] {
        &self.paragraphs
    }

    pub fn paragraph_start(&self, index: usize) -> usize {
        self.starts[index]
    }

    pub fn paragraph_end(&self, index: usize) -> usize {
        self.starts[index] + self.paragraphs[index].utf16_len()
    }

    pub fn utf16_len(&self) -> usize {
        self.paragraph_end(self.paragraphs.len() - 1)
    }

    pub fn position(&self, offset: usize) -> Position {
        let offset = offset.min(self.utf16_len());
        let paragraph = self.starts.partition_point(|&start| start <= offset) - 1;
        let mut remaining = offset - self.starts[paragraph];
        let text = &self.paragraphs[paragraph].text;
        for (byte, character) in text.char_indices() {
            let width = character.len_utf16();
            if remaining < width {
                return Position { paragraph, byte };
            }
            remaining -= width;
        }
        Position {
            paragraph,
            byte: text.len(),
        }
    }

    pub fn offset(&self, position: Position) -> usize {
        let text = &self.paragraphs[position.paragraph].text;
        let byte = floor_char_boundary(text, position.byte.min(text.len()));
        self.starts[position.paragraph] + text[..byte].encode_utf16().count()
    }

    pub fn clamp(&self, offset: usize) -> usize {
        let position = self.position(offset);
        let text = &self.paragraphs[position.paragraph].text;
        let mut cursor = GraphemeCursor::new(position.byte, text.len(), true);
        if cursor.is_boundary(text, 0).unwrap_or(true) {
            return self.offset(position);
        }
        let byte = cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0);
        self.offset(Position { byte, ..position })
    }

    pub fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.clamp(range.start.min(range.end));
        let end = self.clamp(range.end.max(range.start));
        start..end
    }

    pub fn grapheme_before(&self, offset: usize) -> usize {
        let position = self.position(self.clamp(offset));
        if position.byte == 0 {
            return self.offset(position).saturating_sub(1);
        }
        let text = &self.paragraphs[position.paragraph].text;
        let mut cursor = GraphemeCursor::new(position.byte, text.len(), true);
        let byte = cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0);
        self.offset(Position { byte, ..position })
    }

    pub fn grapheme_after(&self, offset: usize) -> usize {
        let position = self.position(self.clamp(offset));
        let text = &self.paragraphs[position.paragraph].text;
        if position.byte == text.len() {
            return (self.offset(position) + 1).min(self.utf16_len());
        }
        let mut cursor = GraphemeCursor::new(position.byte, text.len(), true);
        let byte = cursor.next_boundary(text, 0).ok().flatten().unwrap_or(text.len());
        self.offset(Position { byte, ..position })
    }

    pub fn starts_sentence(&self, offset: usize) -> bool {
        let position = self.position(offset);
        let before = &self.paragraphs[position.paragraph].text[..position.byte];
        let trimmed = before.trim_end_matches(' ');
        trimmed.len() < before.len() && trimmed.ends_with(['.', '!', '?'])
    }

    pub fn text_in(&self, range: Range<usize>) -> String {
        self.slice(range).text()
    }

    pub fn slice(&self, range: Range<usize>) -> Fragment {
        let start = self.position(range.start);
        let end = self.position(range.end.max(range.start));
        let paragraphs = (start.paragraph..=end.paragraph)
            .map(|index| {
                let paragraph = &self.paragraphs[index];
                let from = if index == start.paragraph { start.byte } else { 0 };
                let to = if index == end.paragraph { end.byte } else { paragraph.text.len() };
                Paragraph {
                    text: paragraph.text[from..to].to_owned(),
                    bold: clip_runs(&paragraph.bold, from..to, 0),
                }
            })
            .collect();
        Fragment { paragraphs }
    }

    pub fn bold_before(&self, offset: usize) -> bool {
        let position = self.position(offset);
        let paragraph = &self.paragraphs[position.paragraph];
        let probe = match position.byte {
            0 => 0,
            byte => floor_char_boundary(&paragraph.text, byte - 1),
        };
        paragraph.is_bold_at(probe)
    }

    pub fn is_bold(&self, range: Range<usize>) -> bool {
        match range.is_empty() {
            true => self.typing_bold.unwrap_or_else(|| self.bold_before(range.start)),
            false => self.slice(range).is_bold(),
        }
    }

    pub fn typed(&self, offset: usize, text: &str) -> Fragment {
        let mut fragment = Fragment::plain(text);
        if self.typing_bold.unwrap_or_else(|| self.bold_before(offset)) {
            let first = &mut fragment.paragraphs[0];
            first.bold = vec![0..first.text.len()];
        }
        fragment
    }

    pub fn replace(&mut self, range: Range<usize>, inserted: &str) -> Splice {
        let fragment = Fragment::plain(inserted);
        self.replace_fragment(range, &fragment)
    }

    pub fn replace_fragment(&mut self, range: Range<usize>, fragment: &Fragment) -> Splice {
        let start = self.position(range.start);
        let end = self.position(range.end.max(range.start));
        let head = &self.paragraphs[start.paragraph];
        let tail = &self.paragraphs[end.paragraph];
        let mut replacement = fragment.paragraphs.clone();
        let first = &mut replacement[0];
        let mut bold = clip_runs(&head.bold, 0..start.byte, 0);
        bold.extend(first.bold.iter().map(|run| run.start + start.byte..run.end + start.byte));
        first.text.insert_str(0, &head.text[..start.byte]);
        first.bold = bold;
        let last = replacement.len() - 1;
        let shift = replacement[last].text.len();
        let tail_bold = clip_runs(&tail.bold, end.byte..tail.text.len(), shift);
        let tail_text = tail.text[end.byte..].to_owned();
        let last = &mut replacement[last];
        last.text.push_str(&tail_text);
        last.bold.extend(tail_bold);
        for paragraph in &mut replacement {
            paragraph.bold = merge_runs(std::mem::take(&mut paragraph.bold));
        }
        let inserted = replacement.len();
        let removed = end.paragraph - start.paragraph + 1;
        self.paragraphs.splice(start.paragraph..=end.paragraph, replacement);
        self.recount_from(start.paragraph);
        Splice {
            first: start.paragraph,
            removed,
            inserted,
        }
    }

    fn recount_from(&mut self, first: usize) {
        self.starts.truncate(first);
        let mut next = match first {
            0 => 0,
            _ => self.starts[first - 1] + self.paragraphs[first - 1].utf16_len() + 1,
        };
        for paragraph in &self.paragraphs[first..] {
            self.starts.push(next);
            next += paragraph.utf16_len() + 1;
        }
    }
}

fn clip_runs(runs: &[Range<usize>], window: Range<usize>, target: usize) -> Vec<Range<usize>> {
    runs.iter()
        .filter_map(|run| {
            let start = run.start.max(window.start);
            let end = run.end.min(window.end);
            (start < end).then(|| start - window.start + target..end - window.start + target)
        })
        .collect()
}

fn merge_runs(mut runs: Vec<Range<usize>>) -> Vec<Range<usize>> {
    runs.retain(|run| run.start < run.end);
    runs.sort_by_key(|run| run.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(runs.len());
    for run in runs {
        match merged.last_mut() {
            Some(last) if run.start <= last.end => last.end = last.end.max(run.end),
            _ => merged.push(run),
        }
    }
    merged
}

fn floor_char_boundary(text: &str, mut byte: usize) -> usize {
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

#[cfg(test)]
mod tests;
