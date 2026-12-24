use crate::fonts::Fonts;
use crate::paragraph::ParagraphLayout;
use crate::style::{Paragraph, ParagraphStyle, StyledRange, TextStyle};

const ELLIPSIS: char = '…';
const ONE_LINE_WIDTH: u16 = u16::MAX;

impl Fonts {
    /// Lays out `text`, all of it in `text_style`, on one line, cut with an ellipsis where it is wider than `width`
    /// pixels.
    pub fn lay_out_line_cut_to_width(
        &mut self,
        text: &str,
        style: ParagraphStyle,
        text_style: TextStyle,
        width: u16,
    ) -> ParagraphLayout {
        let whole = self.lay_out_line(text, style, text_style);
        if whole.width() <= f32::from(width) {
            return whole;
        }
        let cuts: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
        let (mut fitting, mut too_long) = (0, cuts.len());
        let mut best = self.lay_out_line(&ELLIPSIS.to_string(), style, text_style);
        while fitting + 1 < too_long {
            let middle = usize::midpoint(fitting, too_long);
            let cut = format!("{}{ELLIPSIS}", text[..cuts[middle]].trim_end());
            let laid_out = self.lay_out_line(&cut, style, text_style);
            if laid_out.width() <= f32::from(width) {
                fitting = middle;
                best = laid_out;
            } else {
                too_long = middle;
            }
        }
        best
    }

    fn lay_out_line(
        &mut self,
        text: &str,
        style: ParagraphStyle,
        text_style: TextStyle,
    ) -> ParagraphLayout {
        let whole_text = [StyledRange {
            range: 0..text.len(),
            style: text_style,
        }];
        let paragraph = Paragraph {
            text,
            styled_ranges: if text_style == TextStyle::PLAIN {
                &[]
            } else {
                &whole_text
            },
            style,
            first_line_indent: 0,
        };
        self.lay_out_paragraph(paragraph, ONE_LINE_WIDTH)
    }
}
