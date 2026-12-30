mod laying_out;

pub use laying_out::lay_out_block;

use std::cell::RefCell;
use std::ops::Range;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector, pixels_from_whole_u32};
use notebook_model::{Affinity, ListPlace, TextPosition};
use text_layout::{CaretOffset, LineAffinity, ParagraphLayout};

use crate::misspelled_underline::draw_misspelled_underline;
use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq)]
enum Look {
    Text,
    SectionBreak {
        divider_width: u16,
        divider_thickness: u16,
    },
    BulletOrDash {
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
    /// The found word of the search hit opened last, as UTF-8 byte offsets into the block's text, if it is in this
    /// block.
    pub found_word: Option<Range<usize>>,
    /// The misspelled words to underline, as UTF-8 byte offsets into the block's text.
    pub misspelled: Vec<Range<usize>>,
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
/// is drawn beside it for its kind. It keeps what it last drew, which its equality ignores.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    paragraph: ParagraphLayout,
    look: Look,
    text_left: u16,
    text_top: u16,
    text_width: u16,
    height_above_space_below: u32,
    space_below: SpaceBelow,
    line_height: u16,
    text_size: u16,
    marker_gap: u16,
    checkbox_size: u16,
    checkbox_border: f32,
    caret_width: u16,
    narrow_room_beside_text: Option<u16>,
    line_break_width: u16,
    kept_drawing: KeptDrawing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpaceBelow {
    before_an_item_of_its_list: u16,
    otherwise: u16,
    item_follows: bool,
}

impl SpaceBelow {
    const fn pixels(self) -> u16 {
        if self.item_follows {
            self.before_an_item_of_its_list
        } else {
            self.otherwise
        }
    }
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
    pub fn height(&self) -> u32 {
        self.height_above_space_below + u32::from(self.space_below.pixels())
    }

    /// Follows whether another list item of the block's list comes after it, which its space below depends on and
    /// nothing else of its layout does.
    pub const fn set_item_follows(&mut self, item_follows: bool) {
        self.space_below.item_follows = item_follows;
    }

    /// The block's place in its list, as it was laid out and followed since.
    #[must_use]
    pub const fn list_place(&self) -> ListPlace {
        ListPlace {
            number: self.list_number(),
            item_follows: self.space_below.item_follows,
        }
    }

    /// The block's text as laid out.
    #[must_use]
    pub const fn paragraph(&self) -> &ParagraphLayout {
        &self.paragraph
    }

    /// The size the block's text is drawn at, in pixels.
    #[must_use]
    pub const fn text_size(&self) -> u16 {
        self.text_size
    }

    /// Where the character after `position`, a text position in the block, starts on its line's baseline, from the
    /// block's top left corner.
    #[must_use]
    pub fn baseline_start(&self, position: TextPosition) -> Option<Point> {
        let offset = position.text_offset.get();
        let lines = self.paragraph.lines();
        let line = lines
            .iter()
            .find(|line| line.text_range.contains(&offset))?;
        let left = self
            .text_rects(&(offset..line.text_range.end))
            .first()?
            .origin
            .x;
        Some(Point::new(left, f32::from(self.text_top) + line.baseline))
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

    /// The rectangle of a list item's list marker, from the block's top left corner: its bullet, dash or number on its
    /// first line, or its checkbox. It is `None` for a block that is not a list item.
    #[must_use]
    pub fn list_marker_rect(&self) -> Option<Rect> {
        match &self.look {
            Look::BulletOrDash { marker } | Look::Numbered { marker, .. } => {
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
    /// affinity says whether it sits at the end of that line or the start of the next. After spaces that run on past
    /// the end of a full line it stops at the end of the room beside the text, where that is narrower than the default
    /// side margin.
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
        let left_in_line = place.x.round() - (width / 2.0).floor();
        let caret_left_at_most = self.narrow_room_beside_text.map_or(f32::INFINITY, |room| {
            f32::from(self.text_width + room) - width
        });
        let left = f32::from(self.text_left) + left_in_line.min(caret_left_at_most);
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

    /// The rectangles of the characters of `range`, UTF-8 byte offsets into the block's text, from the block's top left
    /// corner: one for each line that holds any of them, as tall as the line and as wide as they are.
    #[must_use]
    pub fn text_rects(&self, range: &Range<usize>) -> Vec<Rect> {
        let text_origin = Vector::new(f32::from(self.text_left), f32::from(self.text_top));
        self.paragraph
            .text_rects(range)
            .into_iter()
            .map(|line| line.moved_by(text_origin))
            .collect()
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
        if let Look::SectionBreak {
            divider_width,
            divider_thickness,
        } = &self.look
            && drawn.selected.is_none()
        {
            display_list.push(DisplayItem::FillRect {
                rect: self.divider(text_origin, *divider_width, *divider_thickness),
                colour: theme.separator,
            });
            return display_list;
        }
        self.draw_marker(text_origin, theme, &mut display_list);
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
        self.underline_misspelled(drawn, text_origin, &mut display_list);
        display_list
    }

    fn draw_marker(&self, text_origin: Point, theme: Theme, display_list: &mut DisplayList) {
        let marker_right = text_origin.x - f32::from(self.marker_gap);
        match &self.look {
            Look::Text | Look::SectionBreak { .. } => {}
            Look::BulletOrDash { marker } | Look::Numbered { marker, .. } => {
                marker.draw(
                    Point::new(marker_right - marker.width(), text_origin.y),
                    theme.text_colours(false),
                    display_list,
                );
            }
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

    fn underline_misspelled(
        &self,
        drawn: &DrawnBlock,
        text_origin: Point,
        display_list: &mut DisplayList,
    ) {
        for word in &drawn.misspelled {
            for line in self.paragraph.text_rects(word) {
                let left_bottom = Point::new(
                    text_origin.x + line.origin.x,
                    text_origin.y + line.origin.y + line.size.height,
                );
                draw_misspelled_underline(
                    left_bottom,
                    line.size.width,
                    drawn.theme.misspelled_word,
                    display_list,
                );
            }
        }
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
