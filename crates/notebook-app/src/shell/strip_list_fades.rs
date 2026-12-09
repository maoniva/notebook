use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use super::NotebookShell;
use crate::theme::{STRIP_FADE_ABOVE_COVERED_BOTTOM, STRIP_FADE_BELOW_COVERED_TOP};

impl NotebookShell {
    /// Where the strip's fades lie over the note list, or `None` while it shows none.
    #[must_use]
    pub fn strip_list_fades(&self) -> Option<StripListFades> {
        let state = self
            .host_state
            .filter(|_| self.sidebars.strip.is_some() && self.notes_sidebar_shows())?;
        let place = self
            .notes_sidebar_place()
            .map(super::sidebars::place_in_own_coordinates)?;
        Some(StripListFades {
            room: place.content.overlap(place.shown)?,
            content: place.content,
            covered: state.area.covered,
        })
    }
}

/// Where the strip's fades lie over the note list: across the `room` the sidebar shows of its `content`, below the
/// platform's band at the top and above its band at the bottom, as `covered` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripListFades {
    room: Rect,
    content: Rect,
    covered: geometry::Insets,
}

pub(super) fn draw_strip_list_fades(
    fades: StripListFades,
    paper: Colour,
    display_list: &mut DisplayList,
) {
    let StripListFades {
        room,
        content,
        covered,
    } = fades;
    let top_depth = covered.top + STRIP_FADE_BELOW_COVERED_TOP;
    let bottom_depth = covered.bottom + STRIP_FADE_ABOVE_COVERED_BOTTOM;
    let (left, width) = (room.origin.x, room.size.width);
    display_list.push(DisplayItem::FillRectFadingDown {
        rect: Rect::new(
            Point::new(left, content.origin.y),
            Size::new(width, top_depth),
        ),
        colour: paper,
    });
    display_list.push(DisplayItem::FillRectFadingUp {
        rect: Rect::new(
            Point::new(left, content.origin.y + content.size.height - bottom_depth),
            Size::new(width, bottom_depth),
        ),
        colour: paper,
    });
}
