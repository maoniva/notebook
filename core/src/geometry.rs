use std::ops::Range;

use parley::{Affinity, BoundingBox, Cursor};

use crate::layout::{Flow, PAD_TOP, TextLayout, Typesetter};
use crate::text::{Document, Position};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn max_y(&self) -> f64 {
        self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectionRect {
    pub rect: Rect,
    pub rtl: bool,
    pub contains_start: bool,
    pub contains_end: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    pub offset: usize,
    pub upstream: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Right,
            1 => Self::Left,
            2 => Self::Up,
            _ => Self::Down,
        }
    }
}

pub const CARET_WIDTH: f64 = 2.0;
const NEWLINE_WIDTH: f64 = 5.0;

pub struct Geometry<'a> {
    pub document: &'a Document,
    pub flow: &'a mut Flow,
    pub typesetter: &'a mut Typesetter,
}

fn affinity(upstream: bool) -> Affinity {
    match upstream {
        true => Affinity::Upstream,
        false => Affinity::Downstream,
    }
}

impl Geometry<'_> {
    fn scale(&self) -> f64 {
        f64::from(self.typesetter.style.scale)
    }

    fn layout(&mut self, paragraph: usize) -> &TextLayout {
        self.flow.ensure(paragraph, self.document, self.typesetter)
    }

    fn to_points(&self, paragraph: usize, area: BoundingBox) -> Rect {
        let scale = self.scale();
        let top = f64::from(PAD_TOP) + self.flow.top(paragraph) / scale;
        Rect {
            x: f64::from(self.typesetter.style.margin) + area.x0 / scale,
            y: top + area.y0 / scale,
            width: (area.x1 - area.x0) / scale,
            height: (area.y1 - area.y0) / scale,
        }
    }

    fn cursor(&mut self, caret: Caret) -> (Position, Cursor) {
        let position = self.document.position(caret.offset);
        let layout = self.layout(position.paragraph);
        let cursor = Cursor::from_byte_index(layout, position.byte, affinity(caret.upstream));
        (position, cursor)
    }

    fn caret_of(&self, paragraph: usize, cursor: Cursor) -> Caret {
        let offset = self.document.offset(Position {
            paragraph,
            byte: cursor.index(),
        });
        Caret {
            offset,
            upstream: cursor.affinity() == Affinity::Upstream,
        }
    }

    pub fn caret_rect(&mut self, caret: Caret) -> Rect {
        let width = CARET_WIDTH * self.scale();
        let (position, cursor) = self.cursor(caret);
        let layout = self.layout(position.paragraph);
        let mut area = cursor.geometry(layout, width as f32);
        if let Some(x) = runs::boundary_x(layout, position.byte, caret.upstream) {
            area.x0 = x;
            area.x1 = x + width;
        }
        self.to_points(position.paragraph, area)
    }

    pub fn is_rtl(&mut self, offset: usize) -> bool {
        let paragraph = self.document.position(offset).paragraph;
        self.layout(paragraph).is_rtl()
    }

    pub fn selection_rects(&mut self, range: Range<usize>) -> Vec<SelectionRect> {
        let start = self.document.position(range.start);
        let end = self.document.position(range.end.max(range.start));
        let newline = NEWLINE_WIDTH * self.scale();
        let mut rects = Vec::new();
        for paragraph in start.paragraph..=end.paragraph {
            let text_len = self.document.paragraphs()[paragraph].text.len();
            let from = if paragraph == start.paragraph { start.byte } else { 0 };
            let to = if paragraph == end.paragraph { end.byte } else { text_len };
            let span = runs::Span {
                bytes: from..to,
                container: f64::from(self.typesetter.style.width * self.typesetter.style.scale),
                continues: paragraph != end.paragraph,
            };
            let layout = self.layout(paragraph);
            let base_rtl = layout.is_rtl();
            let mut segments = runs::segments(layout, &span);
            if span.continues && segments.is_empty() {
                segments.push(runs::newline(layout, newline, from == text_len));
            }
            for segment in segments {
                rects.push(SelectionRect {
                    rect: self.to_points(paragraph, segment.area),
                    rtl: base_rtl,
                    contains_start: paragraph == start.paragraph && segment.has_start,
                    contains_end: paragraph == end.paragraph && segment.has_end,
                });
            }
        }
        runs::mark_ends(&mut rects);
        rects
    }

    pub fn closest(&mut self, x: f64, y: f64) -> Caret {
        let scale = self.scale();
        let local_y = (y - f64::from(PAD_TOP)) * scale;
        if local_y < 0.0 {
            return Caret::default();
        }
        if local_y >= self.flow.content_height() {
            return Caret {
                offset: self.document.utf16_len(),
                upstream: false,
            };
        }
        let paragraph = self.flow.paragraph_at(local_y);
        let top = self.flow.top(paragraph);
        let local_x = (x - f64::from(self.typesetter.style.margin)) * scale;
        let layout = self.layout(paragraph);
        let cursor = runs::hit(layout, local_x as f32, (local_y - top) as f32);
        self.caret_of(paragraph, cursor)
    }

    pub fn moved(&mut self, from: Caret, direction: Direction, goal_x: Option<f64>) -> (Caret, f64) {
        let rect = self.caret_rect(from);
        let goal = goal_x.unwrap_or(rect.x);
        let caret = match direction {
            Direction::Up if rect.y - f64::from(PAD_TOP) <= 0.5 => Caret::default(),
            Direction::Up => self.closest(goal, rect.y - 1.0),
            Direction::Down => self.closest(goal, rect.max_y() + 1.0),
            Direction::Left | Direction::Right => self.sideways(from, direction == Direction::Left),
        };
        (caret, goal)
    }

    fn sideways(&mut self, from: Caret, left: bool) -> Caret {
        let (position, cursor) = self.cursor(from);
        let layout = self.layout(position.paragraph);
        let rtl = layout.is_rtl();
        let next = match left {
            true => cursor.previous_visual(layout),
            false => cursor.next_visual(layout),
        };
        if next.index() != cursor.index() {
            return self.caret_of(position.paragraph, next);
        }
        let forward = left == rtl;
        let paragraph_start = self.document.paragraph_start(position.paragraph);
        let paragraph_end = self.document.paragraph_end(position.paragraph);
        let offset = match forward {
            true if paragraph_end < self.document.utf16_len() => paragraph_end + 1,
            false if paragraph_start > 0 => paragraph_start - 1,
            _ => from.offset,
        };
        Caret { offset, upstream: false }
    }

    pub fn line_bounds(&mut self, caret: Caret) -> Range<usize> {
        let (position, cursor) = self.cursor(caret);
        let area = {
            let layout = self.layout(position.paragraph);
            cursor.geometry(layout, 0.0)
        };
        let middle = ((area.y0 + area.y1) / 2.0) as f32;
        let layout = self.layout(position.paragraph);
        let mut bytes = 0..layout.text_len();
        for line in layout.lines() {
            let metrics = line.metrics();
            if middle >= metrics.block_min_coord && middle <= metrics.block_max_coord {
                bytes = line.text_range();
                break;
            }
        }
        let start = self.document.offset(Position {
            paragraph: position.paragraph,
            byte: bytes.start,
        });
        let end = self.document.offset(Position {
            paragraph: position.paragraph,
            byte: bytes.end,
        });
        start..end
    }
}

mod runs;

#[cfg(test)]
mod tests;
