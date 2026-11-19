use geometry::Point;

use crate::paragraph::{Highlighted, ParagraphLayout};

/// Where the caret sits at a text offset of a laid out paragraph: across from the paragraph's left edge, and the
/// line it sits on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretPlace {
    /// How far right of the paragraph's left edge the caret sits, in pixels.
    pub x: f32,
    /// How far the top of the caret's line is below the paragraph's top.
    pub line_top: u32,
    /// The height of the caret's line.
    pub line_height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretStop {
    pub text_offset: usize,
    pub x: f32,
}

/// Each shaped run of `line` once, with where it starts across the line.
///
/// Formats that change only how text is drawn split a shaped run into several glyph runs, and each glyph run hands
/// back the whole shaped run, so a run is taken from the first of its glyph runs alone.
pub fn shaped_runs_of_line<'a>(
    line: &parley::Line<'a, Highlighted>,
) -> Vec<(parley::Run<'a, Highlighted>, f32)> {
    let mut runs: Vec<(parley::Run<'a, Highlighted>, f32)> = Vec::new();
    for item in line.items() {
        let parley::PositionedLayoutItem::GlyphRun(glyph_run) = item else {
            continue;
        };
        let run = glyph_run.run().clone();
        if runs.iter().all(|(seen, _)| seen.index() != run.index()) {
            runs.push((run, glyph_run.offset()));
        }
    }
    runs
}

pub fn caret_stops_of_line(line: &parley::Line<'_, Highlighted>) -> Vec<CaretStop> {
    let mut stops = Vec::new();
    for (run, run_left) in shaped_runs_of_line(line) {
        let mut x = run_left;
        for cluster in run.visual_clusters() {
            let range = cluster.text_range();
            push_stop(&mut stops, range.start, x);
            x += cluster.advance();
            push_stop(&mut stops, range.end, x);
        }
    }
    if stops.is_empty() {
        stops.push(CaretStop {
            text_offset: line.text_range().start,
            x: 0.0,
        });
    }
    stops
}

fn push_stop(stops: &mut Vec<CaretStop>, text_offset: usize, x: f32) {
    if stops
        .last()
        .is_some_and(|last| last.text_offset == text_offset)
    {
        return;
    }
    stops.push(CaretStop { text_offset, x });
}

impl ParagraphLayout {
    /// Where the caret sits at `text_offset`, a UTF-8 byte offset into the paragraph's text.
    ///
    /// At the offset where a line breaks, the caret sits at the start of the next line. An offset inside a
    /// character, or one that no caret stop of the layout holds, sits at the stop before it, and one past the end
    /// sits at the end.
    #[must_use]
    pub fn caret_place(&self, text_offset: usize) -> CaretPlace {
        let line_index = self
            .lines()
            .iter()
            .rposition(|line| line.text_range.start <= text_offset)
            .unwrap_or(0);
        let x = self.caret_stops[line_index]
            .iter()
            .rev()
            .find(|stop| stop.text_offset <= text_offset)
            .or_else(|| self.caret_stops[line_index].first())
            .map_or(0.0, |stop| stop.x);
        let line = &self.lines()[line_index];
        CaretPlace {
            x,
            line_top: line.top,
            line_height: line.height,
        }
    }

    /// The text offset nearest to `point`, given from the paragraph's top left corner: on the line across from it,
    /// the first line above the paragraph and the last below it, at the caret stop nearest it on that line.
    ///
    /// A line that another follows does not offer its end, which is the next line's start, so a point past the
    /// end of such a line hits the place before its last character.
    #[must_use]
    pub fn text_offset_at(&self, point: Point) -> usize {
        let line_index = line_index_at(self, point.y);
        let next_line_start = self
            .lines()
            .get(line_index + 1)
            .map(|line| line.text_range.start);
        self.caret_stops[line_index]
            .iter()
            .filter(|stop| Some(stop.text_offset) != next_line_start)
            .min_by(|one, other| {
                (one.x - point.x)
                    .abs()
                    .total_cmp(&(other.x - point.x).abs())
            })
            .map_or(0, |stop| stop.text_offset)
    }
}

pub fn line_index_at(paragraph: &ParagraphLayout, y: f32) -> usize {
    paragraph
        .lines()
        .iter()
        .rposition(|line| line_top_as_f32(line.top) <= y)
        .unwrap_or(0)
}

fn line_top_as_f32(top: u32) -> f32 {
    f32::from(u16::try_from(top).unwrap_or(u16::MAX))
}
