use std::ops::Range;

use parley::PositionedLayoutItem;

use crate::caret::{CaretOffset, CaretStop, LineAffinity};
use crate::paragraph::{Highlighted, LineLayout, ParagraphLayout};

pub fn lines_broken_inside_a_word(lines: &[LineLayout], text: &str) -> Vec<bool> {
    lines
        .iter()
        .zip(lines.iter().skip(1).map(Some).chain([None]))
        .map(|(line, next)| {
            next.is_some()
                && text
                    .get(line.text_range.start..line.text_range.end)
                    .and_then(|line_text| line_text.chars().next_back())
                    .is_some_and(|last| !last.is_whitespace())
        })
        .collect()
}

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

    /// The index of the line the caret at `caret` sits on: at the offset where a line breaks, the next line, unless
    /// the line breaks inside a word and the caret keeps to the line before.
    #[must_use]
    pub fn line_of(&self, caret: CaretOffset) -> usize {
        let text_offset = caret.text_offset;
        let line_index = self
            .lines()
            .iter()
            .rposition(|line| line.text_range.start <= text_offset)
            .unwrap_or(0);
        let ends_line_before = line_index > 0
            && caret.affinity == LineAffinity::Before
            && self.lines()[line_index].text_range.start == text_offset
            && self.breaks_inside_a_word(line_index - 1);
        if ends_line_before {
            line_index - 1
        } else {
            line_index
        }
    }

    /// The start of the line the caret at `caret` sits on.
    #[must_use]
    pub fn line_start(&self, caret: CaretOffset) -> usize {
        self.lines()
            .get(self.line_of(caret))
            .map_or(0, |line| line.text_range.start)
    }

    /// The end of the line the caret at `caret` sits on. A line that breaks inside a word ends after its last
    /// character, keeping to that line. A line that breaks at a space ends before the space, since its own end is
    /// the next line's start.
    #[must_use]
    pub fn line_end(&self, caret: CaretOffset) -> CaretOffset {
        let line_index = self.line_of(caret);
        let end = self
            .offered_stops(line_index)
            .map(|stop| stop.text_offset)
            .max()
            .unwrap_or(0);
        self.caret_offset_on_line(line_index, end)
    }

    fn next_line_start(&self, line_index: usize) -> Option<usize> {
        self.lines()
            .get(line_index + 1)
            .map(|line| line.text_range.start)
    }

    fn breaks_inside_a_word(&self, line_index: usize) -> bool {
        self.broken_inside_a_word
            .get(line_index)
            .copied()
            .unwrap_or(false)
    }

    fn offered_stops(&self, line_index: usize) -> impl Iterator<Item = &CaretStop> {
        let withheld = self
            .next_line_start(line_index)
            .filter(|_| !self.breaks_inside_a_word(line_index));
        self.caret_stops
            .get(line_index)
            .into_iter()
            .flatten()
            .filter(move |stop| Some(stop.text_offset) != withheld)
    }

    fn caret_offset_on_line(&self, line_index: usize, text_offset: usize) -> CaretOffset {
        let affinity = if self.next_line_start(line_index) == Some(text_offset) {
            LineAffinity::Before
        } else {
            LineAffinity::After
        };
        CaretOffset {
            text_offset,
            affinity,
        }
    }

    /// The caret offset on line `line_index` nearest to `x`, from the paragraph's left edge. A line that breaks
    /// inside a word offers its end, keeping to that line; a line that breaks at a space does not offer its end,
    /// which is the next line's start.
    #[must_use]
    pub fn text_offset_on_line(&self, line_index: usize, x: f32) -> CaretOffset {
        let nearest = self
            .offered_stops(line_index)
            .min_by(|one, other| (one.x - x).abs().total_cmp(&(other.x - x).abs()))
            .map_or(0, |stop| stop.text_offset);
        self.caret_offset_on_line(line_index, nearest)
    }

    fn caret_stop_offsets(&self) -> impl Iterator<Item = usize> + '_ {
        self.caret_stops
            .iter()
            .flatten()
            .map(|stop| stop.text_offset)
    }
}
