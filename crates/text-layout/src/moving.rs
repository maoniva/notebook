use std::ops::Range;

use parley::PositionedLayoutItem;

use crate::paragraph::{Highlighted, ParagraphLayout};

pub fn words_of(layout: &parley::Layout<Highlighted>, text: &str) -> Vec<Range<usize>> {
    let mut segment_starts = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                continue;
            };
            for cluster in glyph_run.run().visual_clusters() {
                if cluster.is_word_boundary() {
                    segment_starts.push(cluster.text_range().start);
                }
            }
        }
    }
    segment_starts.sort_unstable();
    segment_starts.dedup();
    let segment_ends = segment_starts.iter().skip(1).copied().chain([text.len()]);
    segment_starts
        .iter()
        .copied()
        .zip(segment_ends)
        .filter(|(start, end)| {
            text.get(*start..*end)
                .is_some_and(|segment| segment.chars().next().is_some_and(char::is_alphanumeric))
        })
        .map(|(start, end)| start..end)
        .collect()
}

impl ParagraphLayout {
    /// The text offset one character after `text_offset`: the next caret stop, on this line or the next, or `None`
    /// at the paragraph's end. A character is what the layout draws as one cluster, such as a letter with its
    /// combining marks.
    #[must_use]
    pub fn character_after(&self, text_offset: usize) -> Option<usize> {
        self.caret_stop_offsets()
            .filter(|stop| *stop > text_offset)
            .min()
    }

    /// The text offset one character before `text_offset`, or `None` at the paragraph's start.
    #[must_use]
    pub fn character_before(&self, text_offset: usize) -> Option<usize> {
        self.caret_stop_offsets()
            .filter(|stop| *stop < text_offset)
            .max()
    }

    /// The end of the word `text_offset` is in, or of the next word after it, or `None` when no word ends after
    /// it. A word starts with a letter or a digit, where the Unicode word boundaries put it.
    #[must_use]
    pub fn word_end_after(&self, text_offset: usize) -> Option<usize> {
        self.words
            .iter()
            .find(|word| word.end > text_offset)
            .map(|word| word.end)
    }

    /// The start of the word `text_offset` is in, or of the word before it, or `None` when no word starts before
    /// it.
    #[must_use]
    pub fn word_start_before(&self, text_offset: usize) -> Option<usize> {
        self.words
            .iter()
            .rev()
            .find(|word| word.start < text_offset)
            .map(|word| word.start)
    }

    /// The index of the line the caret at `text_offset` sits on: at the offset where a line breaks, the next line.
    #[must_use]
    pub fn line_of(&self, text_offset: usize) -> usize {
        self.lines()
            .iter()
            .rposition(|line| line.text_range.start <= text_offset)
            .unwrap_or(0)
    }

    /// The start of the line the caret at `text_offset` sits on.
    #[must_use]
    pub fn line_start(&self, text_offset: usize) -> usize {
        self.lines()
            .get(self.line_of(text_offset))
            .map_or(0, |line| line.text_range.start)
    }

    /// The end of the line the caret at `text_offset` sits on. A line that another follows ends before its last
    /// character, which is the space it breaks at, since its own end is the next line's start.
    #[must_use]
    pub fn line_end(&self, text_offset: usize) -> usize {
        let line_index = self.line_of(text_offset);
        let next_line_start = self.next_line_start(line_index);
        self.caret_stops
            .get(line_index)
            .into_iter()
            .flatten()
            .map(|stop| stop.text_offset)
            .filter(|offset| Some(*offset) != next_line_start)
            .max()
            .unwrap_or(0)
    }

    fn next_line_start(&self, line_index: usize) -> Option<usize> {
        self.lines()
            .get(line_index + 1)
            .map(|line| line.text_range.start)
    }

    /// The text offset on line `line_index` nearest to `x`, from the paragraph's left edge. A line that another
    /// follows does not offer its end, which is the next line's start.
    #[must_use]
    pub fn text_offset_on_line(&self, line_index: usize, x: f32) -> usize {
        let next_line_start = self.next_line_start(line_index);
        self.caret_stops
            .get(line_index)
            .into_iter()
            .flatten()
            .filter(|stop| Some(stop.text_offset) != next_line_start)
            .min_by(|one, other| (one.x - x).abs().total_cmp(&(other.x - x).abs()))
            .map_or(0, |stop| stop.text_offset)
    }

    fn caret_stop_offsets(&self) -> impl Iterator<Item = usize> + '_ {
        self.caret_stops
            .iter()
            .flatten()
            .map(|stop| stop.text_offset)
    }
}
