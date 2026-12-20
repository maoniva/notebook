use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HostState;
use interface_kit::PanesPlace;

use super::sidebar_strip::strip_sidebar_places;
use super::sidebars::place_in_own_coordinates;
use crate::theme::{STRIP_FADE_ABOVE_COVERED_BOTTOM, STRIP_FADE_BELOW_COVERED_TOP};

/// Where the strip's fades lie over the note list: across the `room` the sidebar shows of its `content`, below the
/// platform's band at the top and above its band at the bottom, as `covered` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripListFades {
    room: Rect,
    content: Rect,
    covered: geometry::Insets,
}

impl StripListFades {
    /// The fades over the note list on `strip` in `state`, or `None` while the notes sidebar shows none of it.
    pub fn over_list_on(strip: PanesPlace, state: &HostState) -> Option<Self> {
        let place = strip_sidebar_places(strip).left;
        if !place.shows() {
            return None;
        }
        let place = place_in_own_coordinates(place);
        Some(Self {
            room: place.content.overlap(place.shown)?,
            content: place.content,
            covered: state.area.covered,
        })
    }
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
