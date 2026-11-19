use std::ops::Range;

use parley::{Affinity, Cursor, Selection};

use crate::layout::TextLayout;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotStyle {
    pub diameter: f64,
    pub period: f64,
    pub below_baseline: f64,
}

pub const SPELLING_DOTS: DotStyle = DotStyle {
    diameter: 3.0,
    period: 4.0,
    below_baseline: 0.0,
};

impl DotStyle {
    pub fn scaled(self, scale: f64) -> Self {
        Self {
            diameter: self.diameter * scale,
            period: self.period * scale,
            below_baseline: self.below_baseline * scale,
        }
    }
}

pub fn spans(layout: &TextLayout, ranges: &[Range<usize>]) -> Vec<(f64, f64, f64)> {
    let mut spans = Vec::new();
    for range in ranges {
        let end = range.end.min(layout.text_len());
        if range.start >= end {
            continue;
        }
        let selection = Selection::new(
            Cursor::from_byte_index(layout, range.start, Affinity::Downstream),
            Cursor::from_byte_index(layout, end, Affinity::Upstream),
        );
        for (area, line) in selection.geometry(layout) {
            let Some(line) = layout.get(line) else {
                continue;
            };
            spans.push((area.x0, area.x1, f64::from(line.metrics().baseline)));
        }
    }
    spans
}

pub fn dots(span: (f64, f64, f64), style: DotStyle) -> Vec<(f64, f64)> {
    let (x0, x1, baseline) = span;
    let width = x1 - x0;
    if width < style.diameter {
        return Vec::new();
    }
    let count = ((width - style.diameter) / style.period).floor() as usize + 1;
    let used = style.diameter + (count - 1) as f64 * style.period;
    let left = (x0 + (width - used) / 2.0).round();
    let y = (baseline + style.below_baseline).round() + style.diameter / 2.0;
    (0..count)
        .map(|index| (left + index as f64 * style.period + style.diameter / 2.0, y))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_are_centred_on_the_word_and_sit_below_the_baseline() {
        let style = DotStyle {
            diameter: 3.0,
            period: 6.0,
            below_baseline: 3.0,
        };
        assert_eq!(dots((10.0, 25.0, 50.0), style), vec![(11.5, 54.5), (17.5, 54.5), (23.5, 54.5)]);
    }

    #[test]
    fn a_span_narrower_than_a_dot_has_none() {
        assert_eq!(dots((10.0, 12.0, 50.0), SPELLING_DOTS), Vec::new());
    }
}
