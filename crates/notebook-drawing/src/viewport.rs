use std::collections::HashMap;
use std::hash::BuildHasher;
use std::ops::Range;

use drawing::{DisplayItem, DisplayList, GlyphRun};
use geometry::{
    Point, Rect, Size, Vector, pixels_from_whole, pixels_from_whole_u32, whole_pixels_at_least,
};
use notebook_model::{BlockId, TextPosition, TextSelection};
use notebook_view::{NotebookView, PlacedBlock};

use crate::block_layout::{BlockDrawing, BlockLayout, DrawnBlock, SelectedInBlock};
use crate::drawn_part::{DrawnPart, DrawnPartKind, DrawnStretch};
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
    /// How far below the content origin, the origin of what is drawn, the top of the viewport lies, in whole pixels: 0
    /// where the origin is the area's top left corner, and as far as the viewport has scrolled from it where the origin
    /// stays with the notes.
    pub viewport_below_content_origin: i32,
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
/// A note separator on the viewport's bottom edge is drawn too, as a host's scroller shows it a fraction of a pixel
/// further.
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
        shown_further_up: 0.0,
    };
    let mut display_list = draw_paper(picture);
    let shown = view.stretch_of_whole_parts();
    let notes = draw_notes_in(view, layouts, picture, contents, &shown);
    display_list.push_all_of(&notes.display_list());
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
    /// How much further up than the picture places it the whole is shown, in pixels, as a host's scroller does that bounces
    /// or lies between two whole pixels: a moved block shows by where that puts it.
    pub shown_further_up: f32,
}

/// A stretch of the notes, as [`draw_notes_in`] draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnNotes {
    /// The parts it draws, from back to front.
    pub parts: Vec<DrawnPart>,
    /// The top left corner of every block drawn that the viewport shows some of, from the content origin, in notebook
    /// order.
    pub places: Vec<(BlockId, Point)>,
    /// The blocks the viewport shows some of whose drawing ran, in the order they are drawn: those whose layout,
    /// selection, found word, misspelled words or theme is not what they were last drawn with. The others' drawing is
    /// the one their layout kept.
    pub drawn_again: Vec<BlockId>,
}

impl DrawnNotes {
    /// What all its parts draw.
    #[must_use]
    pub fn display_list(&self) -> DisplayList {
        let mut display_list = DisplayList::new();
        for part in &self.parts {
            display_list.push_all_of(&part.items);
        }
        display_list
    }
}

/// Draws the note separators and the laid out blocks that lie in `stretch` with some of themselves, each whole.
///
/// They are drawn as [`draw_viewport`] draws those the viewport of `view` shows, but for the paper, which the notebook
/// view draws as an item of its own, with the blocks `contents` moves drawn away from their places. `stretch` is
/// measured from the top of the notebook view and may reach past the viewport. A moved block is drawn wherever its
/// offset puts it in the viewport, over the others.
#[must_use]
pub fn draw_notes_in<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
    contents: ViewportContents<'_>,
    stretch: &Range<u64>,
) -> DrawnNotes {
    let selected_blocks = contents
        .selection
        .and_then(|selection| SelectedBlocks::of(view, selection));
    let text_left = pixels_from_whole(picture.text_left);
    let mut parts = separator_parts(view, picture, stretch);
    let mut places = Vec::new();
    let mut drawn_again = Vec::new();
    let mut draw = |kind: DrawnPartKind, block: BlockId, left_top: Point, top: i32, shows: bool| {
        if let Some(layout) = layouts.get(&block) {
            let drawn = DrawnBlock {
                selected: (selected_blocks.as_ref()).and_then(|selected| selected.in_block(block)),
                found_word: (contents.found_word).and_then(|marked| marked.in_block(block)),
                misspelled: (contents.misspelled.iter())
                    .find(|(holds_them, _)| *holds_them == block)
                    .map_or_else(Vec::new, |(_, words)| words.clone()),
                theme: picture.theme,
            };
            let (items, drawing) = layout.drawn_at(drawn, left_top, |block_list| {
                placed_and_labelled(block_list, left_top, block)
            });
            parts.push(DrawnPart {
                kind,
                stretch: DrawnStretch::from_top(top, layout.height()),
                items,
            });
            if shows && drawing == BlockDrawing::Again {
                drawn_again.push(block);
            }
            if shows {
                places.push((block, left_top));
            }
        }
    };
    let is_moved = |block: BlockId| contents.moved.iter().any(|(moved, _)| *moved == block);
    let viewport = view.viewport_stretch();
    for placed in view.blocks_in(stretch) {
        if let (false, Some(y), Some(top)) = (
            is_moved(placed.block),
            screen_y_anywhere(view, picture, placed.block_top),
            whole_pixels_below_content_origin(view, picture, placed.block_top),
        ) {
            let left_top = Point::new(text_left, y);
            let shows = placed.bottom() > viewport.start && placed.block_top < viewport.end;
            draw(DrawnPartKind::Block, placed.block, left_top, top, shows);
        }
    }
    for (block, left_top) in moved_block_places(view, layouts, picture, contents) {
        let top = whole_pixels_at_least(left_top.y);
        draw(DrawnPartKind::MovedBlock, block, left_top, top, true);
    }
    if !contents.moved.is_empty() {
        put_in_notebook_order(view, &mut places);
    }
    DrawnNotes {
        parts,
        places,
        drawn_again,
    }
}

fn moved_block_places<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
    contents: ViewportContents<'_>,
) -> Vec<(BlockId, Point)> {
    let text_left = geometry::pixels_from_whole(picture.text_left);
    contents
        .moved
        .iter()
        .filter_map(|(block, offset)| {
            let home = view.placed(*block)?;
            let y = screen_y_anywhere(view, picture, home.block_top)?;
            let left_top = Point::new(text_left + offset.x, y + offset.y);
            let height = layouts
                .get(block)
                .map_or(0.0, |layout| pixels_from_whole_u32(layout.height()));
            shows_in_area(picture, left_top.y - contents.shown_further_up, height)
                .then_some((*block, left_top))
        })
        .collect()
}

fn shows_in_area(picture: ViewportPicture, top_from_content_origin: f32, height: f32) -> bool {
    let top_in_area =
        top_from_content_origin - pixels_from_whole(picture.viewport_below_content_origin);
    top_in_area + height > 0.0 && top_in_area < picture.area.height
}

/// The label the viewport gives each glyph run of `block`: its id's bytes as one number.
#[must_use]
pub const fn glyph_run_label(block: BlockId) -> u128 {
    u128::from_be_bytes(block.id().to_bytes())
}

fn placed_and_labelled(block_list: &DisplayList, left_top: Point, block: BlockId) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.make_room_for(block_list.items().len());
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
    display_list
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

fn separator_parts(
    view: &NotebookView,
    picture: ViewportPicture,
    stretch: &Range<u64>,
) -> Vec<DrawnPart> {
    let Some(colour) = picture.note_separator.colour(picture.theme.separator) else {
        return Vec::new();
    };
    let width = picture.note_separator.width_in(picture.text_width);
    let left = picture.text_left + i32::from((picture.text_width - width) / 2);
    let height = NOTE_VIEW_MARGINS.separator_height;
    view.note_separators_in(stretch)
        .iter()
        .filter_map(|separator_top| screen_y_anywhere(view, picture, *separator_top))
        .map(|y| {
            let mut items = DisplayList::new();
            items.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(geometry::pixels_from_whole(left), y),
                    Size::new(f32::from(width), pixels_from_whole_u32(height)),
                ),
                colour,
            });
            DrawnPart {
                kind: DrawnPartKind::NoteSeparator,
                stretch: DrawnStretch::from_top(whole_pixels_at_least(y), height),
                items,
            }
        })
        .collect()
}

/// The caret's rectangle at `caret`, from the content origin of `picture`, or `None` when its block is not laid out or the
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
    let rect = caret_rect_where_laid_out(view, layouts, caret, picture)?;
    shows_in_area(picture, rect.origin.y, rect.size.height).then_some(rect)
}

/// The caret's rectangle at `caret`, wherever its block lies, or `None` when its block is not laid out.
///
/// It is in coordinates from the content origin of `picture`, above or below the viewport when that of `view` does not
/// show the block.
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

/// Draws the caret as a fill of the ink over `rect`, a rectangle from [`caret_rect_in_viewport`] or
/// [`caret_rect_where_laid_out`].
pub fn draw_caret(rect: Rect, picture: ViewportPicture, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect,
        colour: picture.theme.ink,
    });
}

struct SelectedBlocks<'view> {
    blocks: &'view [PlacedBlock],
    start: TextPosition,
    end: TextPosition,
    filled: bool,
}

impl<'view> SelectedBlocks<'view> {
    fn of(view: &'view NotebookView, drawn: ViewportSelection) -> Option<Self> {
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
        let ((first, start), (last, end)) = if key(head) < key(anchor) {
            (head, anchor)
        } else {
            (anchor, head)
        };
        Some(Self {
            blocks: &view.laid_out_blocks()[first..=last],
            start,
            end,
            filled: drawn.filled,
        })
    }

    fn in_block(&self, block: BlockId) -> Option<SelectedInBlock> {
        if !self.blocks.iter().any(|placed| placed.block == block) {
            return None;
        }
        let from = if block == self.start.block {
            self.start.text_offset.get()
        } else {
            0
        };
        let to = if block == self.end.block {
            self.end.text_offset.get()
        } else {
            usize::MAX
        };
        Some(SelectedInBlock {
            text: from..to,
            runs_on: block != self.end.block,
            filled: self.filled,
        })
    }
}

fn screen_y(view: &NotebookView, picture: ViewportPicture, notebook_y: u64) -> Option<f32> {
    let y = screen_y_anywhere(view, picture, notebook_y)?;
    let viewport_height = i32::try_from(view.viewport_height()).ok()?;
    (y < pixels_from_whole(picture.viewport_below_content_origin + viewport_height)).then_some(y)
}

/// How far below the content origin of `picture` the notebook y `notebook_y` of `view` is drawn, as the blocks are.
///
/// It may be above or below the area, and counts the bounce and the scroller's fraction of a pixel. `None`
/// when it is too far away to say.
#[must_use]
pub fn screen_y_anywhere(
    view: &NotebookView,
    picture: ViewportPicture,
    notebook_y: u64,
) -> Option<f32> {
    let whole = whole_pixels_below_content_origin(view, picture, notebook_y)?;
    Some(pixels_from_whole(whole) - picture.scroller_fraction)
}

fn whole_pixels_below_content_origin(
    view: &NotebookView,
    picture: ViewportPicture,
    notebook_y: u64,
) -> Option<i32> {
    let below_origin = i64::try_from(notebook_y).ok()?
        - i64::try_from(view.viewport_offset()).ok()?
        - i64::from(picture.bounce)
        + i64::from(picture.viewport_below_content_origin);
    i32::try_from(below_origin).ok()
}

/// Where the stretch `stretch` of `view`, measured from its top, lies as `picture` draws it, or `None` when it is too far
/// away to say.
#[must_use]
pub fn drawn_stretch_of(
    view: &NotebookView,
    stretch: &Range<u64>,
    picture: ViewportPicture,
) -> Option<DrawnStretch> {
    let drawn_at = |notebook_y| whole_pixels_below_content_origin(view, picture, notebook_y);
    Some(DrawnStretch {
        top: drawn_at(stretch.start)?,
        bottom: drawn_at(stretch.end)?,
    })
}

/// Where the block `block` of `view` lies as `picture` draws it, or `None` when it is not laid out.
#[must_use]
pub fn drawn_stretch_of_block(
    view: &NotebookView,
    block: BlockId,
    picture: ViewportPicture,
) -> Option<DrawnStretch> {
    let placed = view.placed(block)?;
    drawn_stretch_of(view, &(placed.block_top..placed.bottom()), picture)
}
