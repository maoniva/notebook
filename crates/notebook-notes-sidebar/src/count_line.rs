use drawing::DisplayList;
use geometry::{Point, Rect};
use interface_kit::{ControlDescription, ControlId, ControlStates, Role};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

const ONE_LINE_WIDTH: u16 = u16::MAX;

/// Words a person reads in the notes sidebar and cannot press, laid out on one line: the count line, and what an
/// empty notebook says in place of rows.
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

    pub fn says(&self, words: &str) -> bool {
        self.words == words
    }

    pub const fn width(&self) -> f32 {
        self.laid_out.width()
    }

    pub fn draw(&self, origin: Point, colours: TextColours, display_list: &mut DisplayList) {
        self.laid_out.draw(origin, colours, display_list);
    }

    pub fn describe(&self, parent: ControlId, rect: Rect) -> ControlDescription {
        ControlDescription {
            id: self.id,
            parent: Some(parent),
            role: Role::Text,
            label: self.words.clone(),
            value: None,
            rect,
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        }
    }
}
