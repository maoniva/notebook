use std::ops::Range;

use text_layout::{Fonts, Paragraph, ParagraphLayout, StyledRange, TextStyle};

use crate::Theme;

/// A control that does one thing when pressed, with a short label, which can be shown on and can be disabled.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub(crate) label: ParagraphLayout,
    pub(crate) on: bool,
    pub(crate) enabled: bool,
}

impl Button {
    /// An enabled button, not on, whose label is `text` in `style`, laid out in the theme's label type.
    pub fn labelled(fonts: &mut Fonts, text: &str, style: TextStyle, theme: &Theme) -> Self {
        let styled_ranges = [StyledRange {
            range: Range {
                start: 0,
                end: text.len(),
            },
            style,
        }];
        let label = fonts.lay_out_paragraph(
            Paragraph {
                text,
                styled_ranges: &styled_ranges,
                style: theme.label,
            },
            u16::MAX,
        );
        Self {
            label,
            on: false,
            enabled: true,
        }
    }
}
