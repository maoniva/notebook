use std::collections::HashMap;
use std::hash::BuildHasher;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole};
use notebook_model::BlockId;
use notebook_view::NotebookView;

use crate::block_layout::BlockLayout;

/// The colours a notebook view is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    /// The background behind everything.
    pub paper: Colour,
    /// The text.
    pub ink: Colour,
    /// The note separators.
    pub separator: Colour,
}

impl Theme {
    /// Dark ink on light paper.
    pub const LIGHT: Self = Self {
        paper: Colour::opaque(255, 254, 252),
        ink: Colour::opaque(55, 52, 44),
        separator: Colour::opaque(226, 223, 216),
    };

    /// Light ink on dark paper.
    pub const DARK: Self = Self {
        paper: Colour::opaque(18, 18, 18),
        ink: Colour::opaque(237, 233, 223),
        separator: Colour::opaque(60, 58, 54),
    };
}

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
/// separators in it.
///
/// A block in the viewport with no layout in `layouts` is left out.
#[must_use]
pub fn draw_viewport<S: BuildHasher>(
    view: &NotebookView,
    layouts: &HashMap<BlockId, BlockLayout, S>,
    picture: ViewportPicture,
) -> DisplayList {
    let mut display_list = draw_paper(picture);
    let text_left = f32::from(picture.text_left);
    let separators_in_viewport = view
        .note_separators()
        .iter()
        .filter(|separator_top| **separator_top >= view.viewport_offset());
    for separator_top in separators_in_viewport {
        if let Some(y) = screen_y(view, *separator_top) {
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
        let y = screen_y(view, placed.block_top);
        if let (Some(layout), Some(y)) = (layout, y) {
            layout.draw(
                Point::new(text_left, y),
                picture.theme.ink,
                &mut display_list,
            );
        }
    }
    display_list
}

fn screen_y(view: &NotebookView, notebook_y: u64) -> Option<f32> {
    let below_top = i64::try_from(notebook_y).ok()? - i64::try_from(view.viewport_offset()).ok()?;
    if below_top >= i64::from(view.viewport_height()) {
        return None;
    }
    let whole = i32::try_from(below_top).ok()?;
    Some(pixels_from_whole(whole))
}
