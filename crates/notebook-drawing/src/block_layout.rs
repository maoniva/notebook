use std::cell::RefCell;
use std::ops::Range;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole_u32};
use notebook_model::{Affinity, Block, Formats, Kind, TextPosition};
use text_layout::{
    CaretOffset, Fonts, LineAffinity, Paragraph, ParagraphLayout, StyledRange,
    TextLayoutEnvironment, TextStyle,
};

use crate::theme::{KindTypography, Theme, Typography};

const BULLET: &str = "•";

#[derive(Clone, Debug, PartialEq)]
enum Look {
    Text,
    SectionBreak {
        divider_width: u16,
        divider_thickness: u16,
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

/// The part of a block's text a selection covers, as its block is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedInBlock {
    /// The selected text, as UTF-8 byte offsets into the block's text.
    pub text: Range<usize>,
    /// Whether the selection goes on past the block's end.
    pub runs_on: bool,
    /// Whether the selection is filled behind the text.
    pub filled: bool,
}

/// What a laid out block is drawn with: what part of it is selected and marked, and the colours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnBlock {
    /// The part of its text a selection covers, if any.
    pub selected: Option<SelectedInBlock>,
    /// The found word of the search hit opened last, as UTF-8 byte offsets into the block's text, if it is in this block.
    pub found_word: Option<Range<usize>>,
    /// The colours.
    pub theme: Theme,
}

/// Whether a block's drawing ran, or was the one its layout kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockDrawing {
    /// It ran.
    Again,
    /// Its layout kept it.
    Kept,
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
    checkbox_border: f32,
    caret_width: u16,
    line_break_width: u16,
    kept_drawing: KeptDrawing,
}

#[derive(Clone, Debug, Default)]
struct KeptDrawing(RefCell<Option<(DrawnBlock, DisplayList)>>);

impl PartialEq for KeptDrawing {
    fn eq(&self, _: &Self) -> bool {
        true
    }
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

    /// The rectangle of a checkbox list item's checkbox, from the block's top left corner, or `None` for a block of
    /// another kind.
    #[must_use]
    pub fn checkbox_rect(&self) -> Option<Rect> {
        matches!(self.look, Look::Checkbox { .. }).then(|| {
            let size = f32::from(self.checkbox_size);
            let left = f32::from(self.text_left) - f32::from(self.marker_gap) - size;
            let top =
                f32::from(self.text_top) + f32::from((self.line_height - self.checkbox_size) / 2);
            Rect::new(Point::new(left, top), Size::new(size, size))
        })
    }

    /// The rectangle of a list item's list marker, from the block's top left corner: its bullet or number on its first
    /// line, or its checkbox. It is `None` for a block that is not a list item.
    #[must_use]
    pub fn list_marker_rect(&self) -> Option<Rect> {
        match &self.look {
            Look::Bullet { marker } | Look::Numbered { marker, .. } => {
                let right = f32::from(self.text_left) - f32::from(self.marker_gap);
                Some(Rect::new(
                    Point::new(right - marker.width(), f32::from(self.text_top)),
                    Size::new(marker.width(), f32::from(self.line_height)),
                ))
            }
            Look::Checkbox { .. } => self.checkbox_rect(),
            Look::Text | Look::SectionBreak { .. } => None,
        }
    }

    /// The caret's rectangle at `caret`, a text position in the block, from the block's top left corner: as tall as
    /// its line, as wide as the caret, and centred on a whole pixel. Where a line breaks inside a word, its
    /// affinity says whether it sits at the end of that line or the start of the next.
    #[must_use]
    pub fn caret_rect(&self, caret: TextPosition) -> Rect {
        let place = self.paragraph.caret_place(CaretOffset {
            text_offset: caret.text_offset.get(),
            affinity: match caret.affinity {
                Affinity::Before => LineAffinity::Before,
                Affinity::After => LineAffinity::After,
            },
        });
        let width = f32::from(self.caret_width);
        let left = f32::from(self.text_left) + place.x.round() - (width / 2.0).floor();
        let top = u32::from(self.text_top) + place.line_top;
        Rect::new(
            Point::new(left, pixels_from_whole_u32(top)),
            Size::new(width, pixels_from_whole_u32(place.line_height)),
        )
    }

    /// The text offset nearest to `point`, given from the block's top left corner, as a UTF-8 byte offset into the
    /// block's text, with the affinity that keeps it on the line across from `point`. A point in the space above or
    /// below the text hits its first or last line.
    #[must_use]
    pub fn text_offset_at(&self, point: Point) -> (usize, Affinity) {
        let hit = self.paragraph.text_offset_at(Point::new(
            point.x - f32::from(self.text_left),
            point.y - f32::from(self.text_top),
        ));
        let affinity = match hit.affinity {
            LineAffinity::Before => Affinity::Before,
            LineAffinity::After => Affinity::After,
        };
        (hit.text_offset, affinity)
    }

    /// The word under `point`, given from the block's top left corner, as a range of UTF-8 byte offsets into the
    /// block's text. A point in the space above or below the text hits its first or last line.
    #[must_use]
    pub fn word_at(&self, point: Point) -> Range<usize> {
        self.paragraph.word_at(Point::new(
            point.x - f32::from(self.text_left),
            point.y - f32::from(self.text_top),
        ))
    }

    pub(crate) fn drawn_at_origin(&self, drawn: DrawnBlock) -> (DisplayList, BlockDrawing) {
        let mut kept = self.kept_drawing.0.borrow_mut();
        if let Some((kept_drawn, display_list)) = kept.as_ref()
            && *kept_drawn == drawn
        {
            return (display_list.clone(), BlockDrawing::Kept);
        }
        let display_list = self.draw_at_origin(&drawn);
        *kept = Some((drawn, display_list.clone()));
        (display_list, BlockDrawing::Again)
    }

    fn draw_at_origin(&self, drawn: &DrawnBlock) -> DisplayList {
        let theme = drawn.theme;
        let mut display_list = DisplayList::new();
        let text_origin = Point::new(f32::from(self.text_left), f32::from(self.text_top));
        let selection_rects = self.selection_rects(drawn.selected.as_ref());
        match &self.look {
            Look::Text => {}
            Look::SectionBreak { .. } if drawn.selected.is_some() => {}
            Look::SectionBreak {
                divider_width,
                divider_thickness,
            } => {
                fill_selection(
                    &selection_rects,
                    text_origin,
                    theme.selection,
                    &mut display_list,
                );
                display_list.push(DisplayItem::FillRect {
                    rect: self.divider(text_origin, *divider_width, *divider_thickness),
                    colour: theme.separator,
                });
                return display_list;
            }
            Look::Bullet { .. } | Look::Numbered { .. } | Look::Checkbox { .. } => {
                self.draw_marker(text_origin, theme, &mut display_list);
            }
        }
        let checked = matches!(self.look, Look::Checkbox { checked: true });
        let colours = theme.text_colours(checked);
        self.paragraph
            .draw_highlights(text_origin, colours, &mut display_list);
        fill_selection(
            &self.found_word_rects(drawn.found_word.as_ref()),
            text_origin,
            theme.found_word,
            &mut display_list,
        );
        fill_selection(
            &selection_rects,
            text_origin,
            theme.selection,
            &mut display_list,
        );
        self.paragraph
            .draw_over_highlights(text_origin, colours, &mut display_list);
        display_list
    }

    fn draw_marker(&self, text_origin: Point, theme: Theme, display_list: &mut DisplayList) {
        let marker_right = text_origin.x - f32::from(self.marker_gap);
        match &self.look {
            Look::Text | Look::SectionBreak { .. } => {}
            Look::Bullet { marker } | Look::Numbered { marker, .. } => marker.draw(
                Point::new(marker_right - marker.width(), text_origin.y),
                theme.text_colours(false),
                display_list,
            ),
            Look::Checkbox { checked } => {
                let box_right_top = Point::new(marker_right, text_origin.y);
                for rect in self.checkbox(box_right_top, *checked) {
                    display_list.push(DisplayItem::FillRect {
                        rect,
                        colour: theme.ink,
                    });
                }
            }
        }
    }

    fn selection_rects(&self, selected: Option<&SelectedInBlock>) -> Vec<Rect> {
        selected
            .filter(|selected| selected.filled)
            .map_or_else(Vec::new, |selected| {
                self.paragraph.selection_rects(
                    selected.text.clone(),
                    selected.runs_on.then_some(f32::from(self.line_break_width)),
                    f32::from(self.text_width),
                )
            })
    }

    fn found_word_rects(&self, found_word: Option<&Range<usize>>) -> Vec<Rect> {
        found_word.map_or_else(Vec::new, |text| {
            self.paragraph
                .selection_rects(text.clone(), None, f32::from(self.text_width))
                .into_iter()
                .map(widened_by_found_word_overhang)
                .collect()
        })
    }

    fn divider(&self, text_origin: Point, divider_width: u16, divider_thickness: u16) -> Rect {
        let room = self.text_width;
        let width = f32::from(divider_width.min(room));
        let left = text_origin.x + ((f32::from(room) - width) / 2.0).floor();
        let top = text_origin.y + f32::from(self.line_height / 2);
        Rect::new(
            Point::new(left, top),
            Size::new(width, f32::from(divider_thickness)),
        )
    }

    fn checkbox(&self, right_top: Point, checked: bool) -> Vec<Rect> {
        let size = f32::from(self.checkbox_size);
        let top = right_top.y + f32::from((self.line_height - self.checkbox_size) / 2);
        let left = right_top.x - size;
        let rect = |x: f32, y: f32, width: f32, height: f32| {
            Rect::new(Point::new(x, y), Size::new(width, height))
        };
        if checked {
            return vec![rect(left, top, size, size)];
        }
        let border = self.checkbox_border;
        let inside = size - (border + border);
        vec![
            rect(left, top, size, border),
            rect(left, top + size - border, size, border),
            rect(left, top + border, border, inside),
            rect(left + size - border, top + border, border, inside),
        ]
    }
}

/// Lays out a block in `environment`, with its type and spacing from the typography of the environment's text
/// size.
///
/// The block is moved right and narrowed by its indent and, for a list item, by the step its list marker sits in.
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
    let steps = u16::from(block.indent().get()) + u16::from(block.kind().is_list_item());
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
            divider_thickness: typography.section_break_thickness,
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
        Kind::Checkbox { checked } => Look::Checkbox { checked },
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
        checkbox_border: typography.checkbox_border(),
        caret_width: typography.caret_width,
        line_break_width: typography.line_break_width,
        kept_drawing: KeptDrawing::default(),
    }
}

fn widened_by_found_word_overhang(rect: Rect) -> Rect {
    Rect::new(
        Point::new(
            rect.origin.x - f32::from(crate::theme::FOUND_WORD_OVERHANG),
            rect.origin.y,
        ),
        Size::new(
            f32::from(crate::theme::FOUND_WORD_OVERHANG).mul_add(2.0, rect.size.width),
            rect.size.height,
        ),
    )
}

fn fill_selection(
    selection_rects: &[Rect],
    text_origin: Point,
    colour: Colour,
    display_list: &mut DisplayList,
) {
    for rect in selection_rects {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(text_origin.x + rect.origin.x, text_origin.y + rect.origin.y),
                rect.size,
            ),
            colour,
        });
    }
}

const fn kind_typography(typography: &Typography, kind: Kind) -> KindTypography {
    match kind {
        Kind::LargeHeading => typography.large_heading,
        Kind::SmallHeading => typography.small_heading,
        Kind::Body | Kind::Bullet | Kind::Numbered | Kind::Checkbox { .. } => typography.body,
    }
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
