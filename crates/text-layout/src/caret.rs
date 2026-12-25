use geometry::{Point, pixels_from_whole_u32};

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

/// Which of two lines a text offset belongs to where a line breaks inside a word, so that the offset is both the
/// line's end and the next line's start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineAffinity {
    /// The line that ends at the offset.
    Before,
    /// The line that starts at the offset, which is where every offset that is not a line's end sits.
    #[default]
    After,
}

/// A text offset of a laid out paragraph, as UTF-8 bytes into its text, with the line affinity that says which
/// line the caret takes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CaretOffset {
    /// The text offset.
    pub text_offset: usize,
    /// The line the caret takes where a line breaks inside a word at the text offset.
    pub affinity: LineAffinity,
}

impl CaretOffset {
    /// The caret offset at `text_offset` on the line that starts there, if one does.
    #[must_use]
    pub const fn after(text_offset: usize) -> Self {
        Self {
            text_offset,
            affinity: LineAffinity::After,
        }
    }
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
        let run = *glyph_run.run();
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
            x: line.metrics().offset,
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
    /// Where the caret sits at `caret`.
    ///
    /// At the offset where a line breaks, the caret sits at the start of the next line, unless the line breaks
    /// inside a word and the caret keeps to the line before, where it sits at that line's end. An offset inside a
    /// character, or one that no caret stop of the layout holds, sits at the stop before it, and one past the end
    /// sits at the end.
    #[must_use]
    pub fn caret_place(&self, caret: CaretOffset) -> CaretPlace {
        let text_offset = caret.text_offset;
        let line_index = self.line_of(caret);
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

    /// The caret offset nearest to `point`, given from the paragraph's top left corner: on the line across from it,
    /// the first line above the paragraph and the last below it, at the caret stop nearest it on that line.
    ///
    /// A line that breaks inside a word offers its end, keeping to that line, so a point past its end hits the
    /// place after its last character. A line that breaks at a space does not offer its end, which is the next
    /// line's start, so a point past its end hits the place before the space.
    #[must_use]
    pub fn text_offset_at(&self, point: Point) -> CaretOffset {
        let line_index = line_index_at(self, point.y);
        self.text_offset_on_line(line_index, point.x)
    }
}

pub fn line_index_at(paragraph: &ParagraphLayout, y: f32) -> usize {
    paragraph
        .lines()
        .iter()
        .rposition(|line| pixels_from_whole_u32(line.top) <= y)
        .unwrap_or(0)
}
