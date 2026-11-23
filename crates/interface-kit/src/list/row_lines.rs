use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange, TextStyle};

use super::{BuiltRow, ListRow};
use crate::Theme;

const ELLIPSIS: char = '…';
const ONE_LINE_WIDTH: u16 = u16::MAX;

pub fn build_row(row: ListRow, line_width: u16, fonts: &mut Fonts, theme: &Theme) -> BuiltRow {
    let sizes = theme.sizes;
    let first = LineType {
        style: sizes.list_first_line,
        weight: Weight::Plain,
    };
    let first_marked = LineType {
        weight: Weight::Bold,
        ..first
    };
    let second = LineType {
        style: sizes.list_second_line,
        weight: Weight::Plain,
    };
    let first_line = one_line(fonts, &row.first_line, first, line_width);
    let first_line_marked = one_line(fonts, &row.first_line, first_marked, line_width);
    let second_line = row
        .second_line
        .as_deref()
        .map(|text| one_line(fonts, text, second, line_width));
    BuiltRow {
        row,
        line_width,
        first_line,
        first_line_marked,
        second_line,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Weight {
    Plain,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LineType {
    style: ParagraphStyle,
    weight: Weight,
}

fn one_line(fonts: &mut Fonts, text: &str, line_type: LineType, width: u16) -> ParagraphLayout {
    let whole = lay_out(fonts, text, line_type);
    if whole.width() <= f32::from(width) {
        return whole;
    }
    let cuts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let (mut fitting, mut too_long) = (0, cuts.len());
    let mut best = lay_out(fonts, &ELLIPSIS.to_string(), line_type);
    while fitting + 1 < too_long {
        let middle = usize::midpoint(fitting, too_long);
        let cut = format!("{}{ELLIPSIS}", text[..cuts[middle]].trim_end());
        let laid_out = lay_out(fonts, &cut, line_type);
        if laid_out.width() <= f32::from(width) {
            fitting = middle;
            best = laid_out;
        } else {
            too_long = middle;
        }
    }
    best
}

fn lay_out(fonts: &mut Fonts, text: &str, line_type: LineType) -> ParagraphLayout {
    let bold = [StyledRange {
        range: 0..text.len(),
        style: TextStyle::BOLD,
    }];
    let paragraph = Paragraph {
        text,
        styled_ranges: if line_type.weight == Weight::Bold {
            &bold
        } else {
            &[]
        },
        style: line_type.style,
    };
    fonts.lay_out_paragraph(paragraph, ONE_LINE_WIDTH)
}

/// `text` laid out on one line in `style`, cut with an ellipsis where it is wider than `width`.
pub fn cut_to_width(
    fonts: &mut Fonts,
    text: &str,
    style: ParagraphStyle,
    width: u16,
) -> ParagraphLayout {
    let line_type = LineType {
        style,
        weight: Weight::Plain,
    };
    one_line(fonts, text, line_type, width)
}

/// How wide `text` is laid out on one line in `style`.
pub fn width_of(fonts: &mut Fonts, text: &str, style: ParagraphStyle) -> f32 {
    let line_type = LineType {
        style,
        weight: Weight::Plain,
    };
    lay_out(fonts, text, line_type).width()
}
