use std::ops::Range;

use crate::editor::Editor;
use crate::geometry::Rect;
use crate::layout::PAD_TOP;
use crate::text::Position;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub range: Range<usize>,
    pub rect: Rect,
}

pub fn locate(counts: &[u32], number: usize) -> Option<(usize, usize)> {
    let mut first = 0;
    for (paragraph, count) in counts.iter().enumerate() {
        let count = *count as usize;
        if number < first + count {
            return Some((paragraph, number - first));
        }
        first += count;
    }
    None
}

pub fn first_line(counts: &[u32], paragraph: usize) -> usize {
    counts[..paragraph.min(counts.len())].iter().map(|count| *count as usize).sum()
}

impl Editor {
    pub fn line_count(&self) -> usize {
        self.flow.line_counts().iter().map(|count| *count as usize).sum()
    }

    pub fn line_at(&mut self, y: f64) -> usize {
        let scale = f64::from(self.typesetter.style.scale);
        let local = ((y - f64::from(PAD_TOP)) * scale).max(0.0);
        let paragraph = self.flow.paragraph_at(local);
        let within = (local - self.flow.top(paragraph)) as f32;
        let layout = self.flow.ensure(paragraph, &self.text.document, &mut self.typesetter);
        let last = layout.len().saturating_sub(1);
        let line = layout
            .lines()
            .position(|line| within < line.metrics().block_max_coord)
            .unwrap_or(last);
        first_line(self.flow.line_counts(), paragraph) + line
    }

    pub fn line(&mut self, number: usize) -> Option<Line> {
        let (paragraph, index) = locate(self.flow.line_counts(), number)?;
        let scale = f64::from(self.typesetter.style.scale);
        let margin = f64::from(self.typesetter.style.margin);
        let top = f64::from(PAD_TOP) + self.flow.top(paragraph) / scale;
        let layout = self.flow.ensure(paragraph, &self.text.document, &mut self.typesetter);
        let line = layout.get(index.min(layout.len().saturating_sub(1)))?;
        let metrics = line.metrics();
        let bytes = line.text_range();
        let rect = Rect {
            x: margin + f64::from(metrics.offset) / scale,
            y: top + f64::from(metrics.block_min_coord) / scale,
            width: f64::from(metrics.advance) / scale,
            height: f64::from(metrics.block_max_coord - metrics.block_min_coord) / scale,
        };
        let document = &self.text.document;
        let start = document.offset(Position { paragraph, byte: bytes.start });
        let end = document.offset(Position { paragraph, byte: bytes.end });
        Some(Line { range: start..end, rect })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_numbers_run_across_paragraphs() {
        let counts = [1, 3, 2];
        assert_eq!(locate(&counts, 0), Some((0, 0)));
        assert_eq!(locate(&counts, 1), Some((1, 0)));
        assert_eq!(locate(&counts, 3), Some((1, 2)));
        assert_eq!(locate(&counts, 5), Some((2, 1)));
        assert_eq!(locate(&counts, 6), None);
        assert_eq!(first_line(&counts, 2), 4);
    }

    #[test]
    fn lines_of_the_note_come_from_its_layout() {
        let (mut editor, _) = Editor::open(20, 3.0, 375.0, false);
        editor.measure_for(std::time::Duration::from_secs(20));
        let title = editor.line(0).expect("title line");
        assert_eq!(title.range, 0..12);
        assert_eq!(title.rect.y, 8.0);
        assert_eq!(title.rect.height, 22.0);
        let next = editor.line(1).expect("second line");
        assert_eq!(next.range.start, 13);
        assert_eq!(editor.line_at(next.rect.y + 1.0), 1);
        assert_eq!(editor.line_at(title.rect.y + 1.0), 0);
        assert!(editor.line(editor.line_count()).is_none());
    }
}
