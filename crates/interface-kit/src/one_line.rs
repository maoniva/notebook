use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextStyle};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Plain,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LineType {
    pub style: ParagraphStyle,
    pub weight: Weight,
}

pub fn one_line(fonts: &mut Fonts, text: &str, line_type: LineType, width: u16) -> ParagraphLayout {
    let text_style = match line_type.weight {
        Weight::Plain => TextStyle::PLAIN,
        Weight::Bold => TextStyle::BOLD,
    };
    fonts.lay_out_line_cut_to_width(text, line_type.style, text_style, width)
}

/// `text` laid out on one line in `style`, cut with an ellipsis where it is wider than `width`.
pub fn cut_to_width(
    fonts: &mut Fonts,
    text: &str,
    style: ParagraphStyle,
    width: u16,
) -> ParagraphLayout {
    fonts.lay_out_line_cut_to_width(text, style, TextStyle::PLAIN, width)
}

/// How wide `text` is laid out on one line in `style`.
pub fn width_of(fonts: &mut Fonts, text: &str, style: ParagraphStyle) -> f32 {
    fonts
        .lay_out_paragraph(Paragraph::plain(text, style), u16::MAX)
        .width()
}
