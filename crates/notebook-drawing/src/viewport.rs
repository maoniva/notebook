use std::collections::HashMap;
use std::hash::BuildHasher;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole};
use notebook_model::{BlockId, Selection, TextPosition};
use notebook_view::NotebookView;

use crate::block_layout::{BlockLayout, DrawnBlock, SelectedInBlock};
use crate::theme::Theme;

/// Where and how a viewport is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportPicture {
    /// The size of the area the viewport fills, from its top left corner.
    pub area: Size,
    /// How far the left edge of the text is from the area's left edge, in whole pixels.
    pub text_left: u16,
    /// How wide the text is, which is how wide a note separator is drawn.
    pub text_width: u16,
    /// The colours.
    pub theme: Theme,
    /// How far past an end of the notebook view the viewport is drawn while a host's scroller bounces there, in
    /// whole pixels: below the end when positive, above the start when negative, and 0 otherwise.
    pub bounce: i32,
}

/// The selection as a viewport is drawn with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportSelection {
    /// The selection.
    pub selection: Selection,
    /// Whether it is filled behind the text it covers: `false` where the host draws the selection.
    pub filled: bool,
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
    let selected_blocks = selection.and_then(|selection| SelectedBlocks::of(view, selection));
    let mut display_list = draw_paper(picture);
    let text_left = f32::from(picture.text_left);
    let separators_in_viewport = view
        .note_separators()
        .iter()
        .filter(|separator_top| **separator_top >= view.viewport_offset());
    for separator_top in separators_in_viewport {
        if let Some(y) = screen_y(view, picture, *separator_top) {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(text_left, y),
                    Size::new(f32::from(picture.text_width), 1.0),
                ),
                colour: picture.theme.separator,
            });
        }
    }
    for placed in view.blocks_in_viewport() {
        let layout = layouts.get(&placed.block);
        let y = screen_y(view, picture, placed.block_top);
        if let (Some(layout), Some(y)) = (layout, y) {
            let selected = selected_blocks
                .as_ref()
                .and_then(|selected| selected.in_block(view, placed.block));
            let drawn = DrawnBlock {
                left_top: Point::new(text_left, y),
                selected,
            };
            layout.draw(drawn, picture.theme, &mut display_list);
        }
    }
    display_list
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
    let placed = view
        .blocks_in_viewport()
        .into_iter()
        .find(|placed| placed.block == caret.block)?;
    let rect = layouts.get(&caret.block)?.caret_rect(caret.offset.get());
    let block_y = screen_y(view, picture, placed.block_top)?;
    let in_area = Rect::new(
        Point::new(
            rect.origin.x + f32::from(picture.text_left),
            rect.origin.y + block_y,
        ),
        rect.size,
    );
    let shown =
        in_area.origin.y + in_area.size.height > 0.0 && in_area.origin.y < picture.area.height;
    shown.then_some(in_area)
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
        let key = |(index, position): (usize, TextPosition)| (index, position.offset.get());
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
            self.start.1.offset.get()
        } else {
            0
        };
        let to = if index == self.end.0 {
            self.end.1.offset.get()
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
    let below_top = i64::try_from(notebook_y).ok()?
        - i64::try_from(view.viewport_offset()).ok()?
        - i64::from(picture.bounce);
    if below_top >= i64::from(view.viewport_height()) {
        return None;
    }
    let whole = i32::try_from(below_top).ok()?;
    Some(pixels_from_whole(whole))
}
