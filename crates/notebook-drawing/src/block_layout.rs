use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use notebook_model::{Block, Formats, Kind};
use text_layout::{
    Fonts, Paragraph, ParagraphLayout, StyledRange, TextLayoutEnvironment, TextStyle,
};

use crate::theme::{KindTypography, Theme, Typography};

const BULLET: &str = "•";

#[derive(Clone, Debug, PartialEq)]
enum Look {
    Text,
    SectionBreak {
        divider_width: u16,
    },
    Bullet {
        marker: ParagraphLayout,
    },
    Numbered {
        number: u32,
        marker: ParagraphLayout,
    },
    Checkbox {
        checked: bool,
    },
}

/// A block laid out in a text layout environment: its text as laid out, where the text sits in the block, and what
/// is drawn beside it for its kind.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    paragraph: ParagraphLayout,
    look: Look,
    text_left: u16,
    text_top: u16,
    text_width: u16,
    height: u32,
    line_height: u16,
    marker_gap: u16,
    checkbox_size: u16,
}

impl BlockLayout {
    /// The block's height: the space above its text, its lines and the space below them, in whole pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The block's text as laid out.
    #[must_use]
    pub const fn paragraph(&self) -> &ParagraphLayout {
        &self.paragraph
    }

    /// How far the block's text sits right of the text's left edge, for its indent and its list marker.
    #[must_use]
    pub const fn text_left(&self) -> u16 {
        self.text_left
    }

    /// How far the block's text sits below the block's top: the space above it.
    #[must_use]
    pub const fn text_top(&self) -> u16 {
        self.text_top
    }

    /// The number drawn before a numbered item, or `None` for a block of another kind.
    #[must_use]
    pub const fn list_number(&self) -> Option<u32> {
        match self.look {
            Look::Numbered { number, .. } => Some(number),
            _ => None,
        }
    }

    pub(crate) fn draw(&self, block_left_top: Point, theme: Theme, display_list: &mut DisplayList) {
        let text_origin = Point::new(
            block_left_top.x + f32::from(self.text_left),
            block_left_top.y + f32::from(self.text_top),
        );
        let marker_right = text_origin.x - f32::from(self.marker_gap);
        match &self.look {
            Look::Text => {}
            Look::SectionBreak { divider_width } => {
                self.draw_divider(text_origin, *divider_width, theme, display_list);
                return;
            }
            Look::Bullet { marker } | Look::Numbered { marker, .. } => marker.draw(
                Point::new(marker_right - marker.width(), text_origin.y),
                theme.text_colours(false),
                display_list,
            ),
            Look::Checkbox { checked } => {
                self.draw_checkbox(
                    Point::new(marker_right, text_origin.y),
                    *checked,
                    theme,
                    display_list,
                );
            }
        }
        let checked = matches!(self.look, Look::Checkbox { checked: true });
        self.paragraph
            .draw(text_origin, theme.text_colours(checked), display_list);
    }

    fn draw_divider(
        &self,
        text_origin: Point,
        divider_width: u16,
        theme: Theme,
        display_list: &mut DisplayList,
    ) {
        let room = self.text_width;
        let width = f32::from(divider_width.min(room));
        let left = text_origin.x + ((f32::from(room) - width) / 2.0).floor();
        let top = text_origin.y + f32::from(self.line_height / 2);
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(left, top), Size::new(width, 1.0)),
            colour: theme.separator,
        });
    }

    fn draw_checkbox(
        &self,
        right_top: Point,
        checked: bool,
        theme: Theme,
        display_list: &mut DisplayList,
    ) {
        let size = f32::from(self.checkbox_size);
        let top = right_top.y + f32::from((self.line_height - self.checkbox_size) / 2);
        let left = right_top.x - size;
        let mut fill = |x: f32, y: f32, width: f32, height: f32| {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(Point::new(x, y), Size::new(width, height)),
                colour: theme.ink,
            });
        };
        if checked {
            fill(left, top, size, size);
            return;
        }
        let border = (size / 10.0).max(1.0);
        fill(left, top, size, border);
        fill(left, top + size - border, size, border);
        fill(left, top + border, border, size - border * 2.0);
        fill(
            left + size - border,
            top + border,
            border,
            size - border * 2.0,
        );
    }
}

/// Lays out a block in `environment`, with its type and spacing from the typography of the environment's text
/// size, moved right and narrowed by its indent and, for a list item, by the step its list marker sits in.
///
/// A numbered item draws `list_number`; a block of another kind ignores it. An indent never takes more than half
/// the width given to text.
pub fn lay_out_block(
    fonts: &mut Fonts,
    block: &Block,
    list_number: Option<u32>,
    environment: TextLayoutEnvironment,
) -> BlockLayout {
    let typography = Typography::at_text_size(environment.text_size);
    let kind_typography = kind_typography(&typography, block.kind());
    let steps = u16::from(block.indent().get()) + u16::from(is_list_item(block.kind()));
    let text_left = (typography.indent_step * steps).min(environment.text_width / 2);
    let styled_ranges = styled_ranges(block);
    let paragraph = fonts.lay_out_paragraph(
        Paragraph {
            text: block.text(),
            styled_ranges: &styled_ranges,
            style: kind_typography.paragraph,
        },
        environment.text_width - text_left,
    );
    let mut marker = |text: &str| {
        fonts.lay_out_paragraph(
            Paragraph::plain(text, typography.body.paragraph),
            environment.text_width,
        )
    };
    let look = match block.kind() {
        Kind::Body if block.is_section_break() => Look::SectionBreak {
            divider_width: typography.section_break_width,
        },
        Kind::Body | Kind::LargeHeading | Kind::SmallHeading => Look::Text,
        Kind::Bullet => Look::Bullet {
            marker: marker(BULLET),
        },
        Kind::Numbered => {
            let number = list_number.unwrap_or(1);
            Look::Numbered {
                number,
                marker: marker(&format!("{number}.")),
            }
        }
        Kind::Task { done } => Look::Checkbox { checked: done },
    };
    BlockLayout {
        height: u32::from(kind_typography.space_above)
            + paragraph.height()
            + u32::from(kind_typography.space_below),
        paragraph,
        look,
        text_left,
        text_top: kind_typography.space_above,
        text_width: environment.text_width - text_left,
        line_height: kind_typography.paragraph.line_height,
        marker_gap: typography.marker_gap,
        checkbox_size: typography.checkbox_size,
    }
}

const fn kind_typography(typography: &Typography, kind: Kind) -> KindTypography {
    match kind {
        Kind::LargeHeading => typography.large_heading,
        Kind::SmallHeading => typography.small_heading,
        Kind::Body | Kind::Bullet | Kind::Numbered | Kind::Task { .. } => typography.body,
    }
}

const fn is_list_item(kind: Kind) -> bool {
    matches!(kind, Kind::Bullet | Kind::Numbered | Kind::Task { .. })
}

fn styled_ranges(block: &Block) -> Vec<StyledRange> {
    const STYLES: [(Formats, TextStyle); 5] = [
        (Formats::BOLD, TextStyle::BOLD),
        (Formats::ITALIC, TextStyle::ITALIC),
        (Formats::UNDERLINE, TextStyle::UNDERLINE),
        (Formats::STRIKETHROUGH, TextStyle::STRIKETHROUGH),
        (Formats::HIGHLIGHT, TextStyle::HIGHLIGHT),
    ];
    block
        .spans()
        .iter()
        .map(|span| StyledRange {
            range: span.start.get()..span.end.get(),
            style: STYLES
                .iter()
                .filter(|(format, _)| span.formats.contains(*format))
                .fold(TextStyle::PLAIN, |style, (_, text_style)| {
                    style.with(*text_style)
                }),
        })
        .collect()
}
