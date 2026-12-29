use drawing::DisplayList;
use geometry::Point;
use interface_kit::ControlId;
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

const ONE_LINE_WIDTH: u16 = u16::MAX;

/// Words a person reads in the notes sidebar and cannot press, laid out on one line: what an empty notebook says in
/// place of rows, and the note list's heading.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarWords {
    id: ControlId,
    words: String,
    laid_out: ParagraphLayout,
}

impl SidebarWords {
    pub fn new(id: ControlId, words: String, style: ParagraphStyle, fonts: &mut Fonts) -> Self {
        let laid_out = fonts.lay_out_paragraph(Paragraph::plain(&words, style), ONE_LINE_WIDTH);
        Self {
            id,
            words,
            laid_out,
        }
    }

    /// The words, cut with an ellipsis where they are wider than `width`, but read whole by [`Self::words`].
    pub fn cut_to_width(
        id: ControlId,
        words: String,
        style: ParagraphStyle,
        width: u16,
        fonts: &mut Fonts,
    ) -> Self {
        let laid_out = interface_kit::cut_to_width(fonts, &words, style, width);
        Self {
            id,
            words,
            laid_out,
        }
    }

    pub fn words(&self) -> &str {
        &self.words
    }

    pub const fn width(&self) -> f32 {
        self.laid_out.width()
    }

    pub fn draw(&self, origin: Point, colours: TextColours, display_list: &mut DisplayList) {
        self.laid_out.draw(origin, colours, display_list);
    }
}
