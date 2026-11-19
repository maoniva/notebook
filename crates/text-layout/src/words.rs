use std::ops::Range;

use geometry::Point;

use crate::caret::line_index_at;
use crate::paragraph::{Highlighted, ParagraphLayout};

pub fn word_boundaries_of_line(line: &parley::Line<'_, Highlighted>) -> Vec<usize> {
    let mut boundaries = Vec::new();
    for item in line.items() {
        let parley::PositionedLayoutItem::GlyphRun(glyph_run) = item else {
            continue;
        };
        for cluster in glyph_run.run().visual_clusters() {
            if cluster.is_word_boundary() {
                boundaries.push(cluster.text_range().start);
            }
        }
    }
    boundaries
}

impl ParagraphLayout {
    /// The word under `point`, given from the paragraph's top left corner, as a range of UTF-8 byte offsets into the
    /// paragraph's text: the run of letters, of spaces or of punctuation between two word boundaries that holds the
    /// character across from the point, on the line across from it.
    ///
    /// A point left of a line's text hits its first character, and one right of it its last. An empty paragraph
    /// has an empty word at its start.
    #[must_use]
    pub fn word_at(&self, point: Point) -> Range<usize> {
        let line_index = line_index_at(self, point.y);
        let stops = &self.caret_stops[line_index];
        let character = stops
            .windows(2)
            .take_while(|pair| pair[0].x <= point.x)
            .last()
            .or_else(|| stops.windows(2).next())
            .map(|pair| pair[0].text_offset);
        let Some(character) = character else {
            return stops.first().map_or(0..0, |stop| stop.text_offset..stop.text_offset);
        };
        let text_end = self.lines().last().map_or(0, |line| line.text_range.end);
        let start = self
            .word_boundaries
            .iter()
            .rev()
            .find(|boundary| **boundary <= character)
            .copied()
            .unwrap_or(0);
        let end = self
            .word_boundaries
            .iter()
            .find(|boundary| **boundary > character)
            .copied()
            .unwrap_or(text_end);
        start..end
    }
}
