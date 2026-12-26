use std::collections::HashMap;
use std::hash::BuildHasher;
use std::ops::Range;

use drawing::{DisplayItem, DisplayList, GlyphRun};
use geometry::{Point, Rect, Size, Vector, pixels_from_whole, pixels_from_whole_u32};
use notebook_model::{BlockId, TextPosition, TextSelection};
use notebook_view::NotebookView;

use crate::block_layout::{BlockDrawing, BlockLayout, DrawnBlock, SelectedInBlock};
use crate::note_separator_look::NoteSeparatorLook;
use crate::theme::{NOTE_VIEW_MARGINS, Theme};

/// Where and how a viewport is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportPicture {
    /// The size of the area the viewport fills, from its top left corner.
    pub area: Size,
    /// How far the left edge of the text is from the area's left edge, in whole pixels: negative while the text
    /// column lies partly left of the area, as when the notebook view slides aside on a phone.
    pub text_left: i32,
    /// How wide the text is, which is how wide a note separator is drawn at most.
    pub text_width: u16,
    /// The colours.
    pub theme: Theme,
    /// How far past an end of the notebook view the viewport is drawn while a host's scroller bounces there, in
    /// whole pixels: below the end when positive, above the start when negative, and 0 otherwise.
    pub bounce: i32,
    /// How far past the whole pixel under it a host's scroller lies, floored to a whole device pixel: from 0 up to
    /// under 1. The notes are drawn that much further up, so that they move by each device pixel the scroller moves
    /// while the viewport offset stays a whole pixel, and a glyph's edges stay on the device pixels at rest.
    pub scroller_fraction: f32,
    /// How the note separators look.
    pub note_separator: NoteSeparatorLook,
}

/// The selection as a viewport is drawn with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportSelection {
    /// The selection.
    pub selection: TextSelection,
    /// Whether it is filled behind the text it covers: `false` where the host draws the selection.
    pub filled: bool,
}

/// The found word of the search hit opened last as a viewport marks it: a block and a range of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoundWordDrawn<'a> {
    /// The block the found word is in.
    pub block: BlockId,
    /// The found word, as UTF-8 byte offsets into the block's text.
    pub found_word: &'a Range<usize>,
}

impl FoundWordDrawn<'_> {
    fn in_block(self, block: BlockId) -> Option<Range<usize>> {
        (self.block == block).then(|| self.found_word.clone())
    }
}

/// Draws the paper alone over the area of `picture`, as a viewport shows when there is no notebook view.
#[must_use]
pub fn draw_paper(picture: ViewportPicture) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::default(), picture.area),
        colour: picture.theme.paper,
    });
    display_list
}

/// Draws what the viewport of `view` shows: the paper, the laid out blocks in it at their block tops, and the note
/// separators in it, with `selection` filled behind the text it covers when it is filled.
///
/// A section break is drawn as a divider, except while `selection` touches it, when its text is drawn so that it can
/// be edited. A block in the viewport with no layout in `layouts` is left out. A selection is drawn, and touches a
/// section break, only while both its ends are in laid out blocks, which give their order, and a caret is not drawn
/// here.
#[must_use]
pub fn draw_viewport<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
    selection: Option<ViewportSelection>,
) -> DisplayList {
    let contents = ViewportContents {
        selection,
        found_word: None,
        misspelled: &[],
        moved: &[],
    };
    let mut display_list = draw_paper(picture);
    let notes = draw_viewport_with_moved_blocks(view, layouts, picture, contents);
    display_list.make_room_for(notes.display_list.items().len());
    for item in notes.display_list.into_items() {
        display_list.push(item);
    }
    display_list
}

/// What a viewport is drawn with besides its blocks at their places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportContents<'a> {
    /// The selection, if any.
    pub selection: Option<ViewportSelection>,
    /// The match of the search hit opened last, filled behind its text under the selection, if any.
    pub found_word: Option<FoundWordDrawn<'a>>,
    /// The misspelled words to underline, as UTF-8 byte offsets into the text of the block each is in.
    pub misspelled: &'a [(BlockId, Vec<Range<usize>>)],
    /// The blocks drawn away from their block tops, each with how far right and down of its place it is drawn, in
    /// whole pixels, in the order they are drawn, over every other block.
    pub moved: &'a [(BlockId, Vector)],
}

/// What a viewport shows, as [`draw_viewport_with_moved_blocks`] draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnViewport {
    /// What it draws.
    pub display_list: DisplayList,
    /// The top left corner in the area of every block drawn, in notebook order.
    pub places: Vec<(BlockId, Point)>,
    /// The blocks whose drawing ran, in the order they are drawn: those whose layout, selection, found word,
    /// misspelled words or theme is not what they were last drawn with. The others' drawing is the one their layout kept.
    pub drawn_again: Vec<BlockId>,
}

/// Draws what the viewport of `view` shows as [`draw_viewport`] does, but for the paper, which the notebook view
/// draws as an item of its own, with the blocks `contents` moves drawn away from their places.
///
/// A moved block is drawn wherever its offset puts it in the viewport, over the others.
#[must_use]
pub fn draw_viewport_with_moved_blocks<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
    contents: ViewportContents<'_>,
) -> DrawnViewport {
    let selected_blocks = contents
        .selection
        .and_then(|selection| SelectedBlocks::of(view, selection));
    let mut display_list = DisplayList::new();
    let text_left = geometry::pixels_from_whole(picture.text_left);
    draw_separators(view, picture, &mut display_list);
    let mut places = Vec::new();
    let mut drawn_again = Vec::new();
    let mut block_lists = Vec::new();
    let mut draw = |block: BlockId, left_top: Point| {
        if let Some(layout) = layouts.get(&block) {
            let selected = selected_blocks
                .as_ref()
                .and_then(|selected| selected.in_block(view, block));
            let found_word = contents
                .found_word
                .and_then(|marked| marked.in_block(block));
            let misspelled = contents
                .misspelled
                .iter()
                .find(|(holds_them, _)| *holds_them == block)
                .map_or_else(Vec::new, |(_, words)| words.clone());
            let drawn = DrawnBlock {
                selected,
                found_word,
                misspelled,
                theme: picture.theme,
            };
            let (block_list, drawing) = layout.drawn_at_origin(drawn);
            block_lists.push((block, left_top, block_list));
            if drawing == BlockDrawing::Again {
                drawn_again.push(block);
            }
            places.push((block, left_top));
        }
    };
    let is_moved = |block: BlockId| contents.moved.iter().any(|(moved, _)| *moved == block);
    for placed in view.blocks_in_viewport() {
        if let (false, Some(y)) = (
            is_moved(placed.block),
            screen_y(view, picture, placed.block_top),
        ) {
            draw(placed.block, Point::new(text_left, y));
        }
    }
    for (block, left_top) in moved_block_places(view, layouts, picture, contents.moved) {
        draw(block, left_top);
    }
    push_block_lists(&block_lists, &mut display_list);
    if !contents.moved.is_empty() {
        put_in_notebook_order(view, &mut places);
    }
    DrawnViewport {
        display_list,
        places,
        drawn_again,
    }
}

fn moved_block_places<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
    moved: &[(BlockId, Vector)],
) -> Vec<(BlockId, Point)> {
    let text_left = geometry::pixels_from_whole(picture.text_left);
    moved
        .iter()
        .filter_map(|(block, offset)| {
            let home = view.placed(*block)?;
            let y = screen_y_anywhere(view, picture, home.block_top)?;
            let left_top = Point::new(text_left + offset.x, y + offset.y);
            let height = layouts
                .get(block)
                .map_or(0.0, |layout| pixels_from_whole_u32(layout.height()));
            (left_top.y + height > 0.0 && left_top.y < picture.area.height)
                .then_some((*block, left_top))
        })
        .collect()
}

/// The label the viewport gives each glyph run of `block`: its id's bytes as one number.
#[must_use]
pub const fn glyph_run_label(block: BlockId) -> u128 {
    u128::from_be_bytes(block.id().to_bytes())
}

fn push_block_lists(block_lists: &[(BlockId, Point, DisplayList)], display_list: &mut DisplayList) {
    display_list.make_room_for(
        block_lists
            .iter()
            .map(|(_, _, block_list)| block_list.items().len())
            .sum(),
    );
    for (block, left_top, block_list) in block_lists {
        push_placed_and_labelled(block_list, *left_top, *block, display_list);
    }
}

fn push_placed_and_labelled(
    block_list: &DisplayList,
    left_top: Point,
    block: BlockId,
    display_list: &mut DisplayList,
) {
    let label = glyph_run_label(block);
    let right_and_down = Vector::new(left_top.x, left_top.y);
    for item in block_list.items() {
        display_list.push(match item.clone().moved_by(right_and_down) {
            DisplayItem::GlyphRun(run) => DisplayItem::GlyphRun(GlyphRun {
                label: Some(label),
                ..run
            }),
            other => other,
        });
    }
}

fn put_in_notebook_order(view: &NotebookView, places: &mut [(BlockId, Point)]) {
    let order: HashMap<BlockId, usize> = view
        .laid_out_blocks()
        .iter()
        .enumerate()
        .map(|(index, placed)| (placed.block, index))
        .collect();
    places.sort_by_key(|(block, _)| order.get(block).copied());
}

fn draw_separators(view: &NotebookView, picture: ViewportPicture, display_list: &mut DisplayList) {
    let Some(colour) = picture.note_separator.colour(picture.theme.separator) else {
        return;
    };
    let width = picture.note_separator.width_in(picture.text_width);
    let left = picture.text_left + i32::from((picture.text_width - width) / 2);
    let separators_in_viewport = view
        .note_separators()
        .iter()
        .filter(|separator_top| **separator_top >= view.viewport_offset());
    for separator_top in separators_in_viewport {
        if let Some(y) = screen_y(view, picture, *separator_top) {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(geometry::pixels_from_whole(left), y),
                    Size::new(
                        f32::from(width),
                        pixels_from_whole_u32(NOTE_VIEW_MARGINS.separator_height),
                    ),
                ),
                colour,
            });
        }
    }
}

/// The caret's rectangle at `caret`, in the area `picture` fills, or `None` when its block is not laid out or the
/// viewport of `view` does not show it.
#[must_use]
pub fn caret_rect_in_viewport<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    caret: TextPosition,
    picture: ViewportPicture,
) -> Option<Rect> {
    let in_viewport = view
        .blocks_in_viewport()
        .iter()
        .any(|placed| placed.block == caret.block);
    let placed = view.placed(caret.block).filter(|_| in_viewport)?;
    screen_y(view, picture, placed.block_top)?;
    let in_area = caret_rect_where_laid_out(view, layouts, caret, picture)?;
    let shown =
        in_area.origin.y + in_area.size.height > 0.0 && in_area.origin.y < picture.area.height;
    shown.then_some(in_area)
}

/// The caret's rectangle at `caret`, wherever its block lies, or `None` when its block is not laid out.
///
/// It is in the coordinates of the area `picture` fills, above or below that area when the viewport of `view` does
/// not show the block.
#[must_use]
pub fn caret_rect_where_laid_out<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    caret: TextPosition,
    picture: ViewportPicture,
) -> Option<Rect> {
    let placed = view.placed(caret.block)?;
    let rect = layouts.get(&caret.block)?.caret_rect(caret);
    let block_y = screen_y_anywhere(view, picture, placed.block_top)?;
    Some(Rect::new(
        Point::new(
            rect.origin.x + geometry::pixels_from_whole(picture.text_left),
            rect.origin.y + block_y,
        ),
        rect.size,
    ))
}

/// Draws the caret as a fill of the ink over `rect`, a rectangle from [`caret_rect_in_viewport`].
pub fn draw_caret(rect: Rect, picture: ViewportPicture, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect,
        colour: picture.theme.ink,
    });
}

struct SelectedBlocks {
    start: (usize, TextPosition),
    end: (usize, TextPosition),
    filled: bool,
}

impl SelectedBlocks {
    fn of(view: &NotebookView, drawn: ViewportSelection) -> Option<Self> {
        let selection = drawn.selection;
        let place = |position: TextPosition| {
            let index = view
                .laid_out_blocks()
                .iter()
                .position(|placed| placed.block == position.block)?;
            Some((index, position))
        };
        let (anchor, head) = (place(selection.anchor)?, place(selection.head)?);
        let key = |(index, position): (usize, TextPosition)| (index, position.text_offset.get());
        let (start, end) = if key(head) < key(anchor) {
            (head, anchor)
        } else {
            (anchor, head)
        };
        Some(Self {
            start,
            end,
            filled: drawn.filled,
        })
    }

    fn in_block(&self, view: &NotebookView, block: BlockId) -> Option<SelectedInBlock> {
        let index = view
            .laid_out_blocks()
            .iter()
            .position(|placed| placed.block == block)?;
        if index < self.start.0 || index > self.end.0 {
            return None;
        }
        let from = if index == self.start.0 {
            self.start.1.text_offset.get()
        } else {
            0
        };
        let to = if index == self.end.0 {
            self.end.1.text_offset.get()
        } else {
            usize::MAX
        };
        Some(SelectedInBlock {
            text: from..to,
            runs_on: index < self.end.0,
            filled: self.filled,
        })
    }
}

fn screen_y(view: &NotebookView, picture: ViewportPicture, notebook_y: u64) -> Option<f32> {
    let y = screen_y_anywhere(view, picture, notebook_y)?;
    (y < pixels_from_whole(i32::try_from(view.viewport_height()).ok()?)).then_some(y)
}

/// How far below the top of the area of `picture` the notebook y `notebook_y` of `view` is drawn, as the blocks are.
///
/// It may be above the top or below the bottom, and counts the bounce and the scroller's fraction of a pixel. `None`
/// when it is too far away to say.
#[must_use]
pub fn screen_y_anywhere(
    view: &NotebookView,
    picture: ViewportPicture,
    notebook_y: u64,
) -> Option<f32> {
    let below_top = i64::try_from(notebook_y).ok()?
        - i64::try_from(view.viewport_offset()).ok()?
        - i64::from(picture.bounce);
    let whole = i32::try_from(below_top).ok()?;
    Some(pixels_from_whole(whole) - picture.scroller_fraction)
}
