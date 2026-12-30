use geometry::{Rect, pixels_from_f64};
use host_contract::ScrollAxis;

use crate::describing::{ControlId, clipped_to, has_area, moved_to_place};
use crate::kit_scroller::axis::AlongAxis;
use crate::view_tree::node::Node;
use crate::view_tree::node::scrolling::NodeScroller;

const LAYOUT_TOLERANCE: f64 = 0.01;

/// What the scroll views inside a view did to show a control: nothing, or one waits to scroll until some of it shows,
/// which only its place now keeps it from, or until the finger that drags it lets it go, or one moved, so that the
/// views are laid out and the control asked for again. Of two scroll views' outcomes the later one here is the outcome
/// of both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScrollOutcome {
    Nothing,
    Waits,
    Moved,
}

/// Where a control is once the scroll views inside a view have scrolled to it, in the app area, and what they did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrolledTo {
    rect: Rect,
    pub outcome: ScrollOutcome,
}

struct ControlInRegion {
    scroller_offset: f64,
    before_region: f64,
    past_region: f64,
    length: f64,
    region_length: f64,
}

impl ControlInRegion {
    fn new(control: Rect, region: Rect, axis: ScrollAxis, scroller_offset: f64) -> Self {
        let start = f64::from(axis.of_point(control.origin));
        let region_start = f64::from(axis.of_point(region.origin));
        let length = f64::from(axis.of_size(control.size));
        let region_length = f64::from(axis.of_size(region.size));
        Self {
            scroller_offset,
            before_region: region_start - start,
            past_region: start + length - region_start - region_length,
            length,
            region_length,
        }
    }

    fn shows_whole_from_the_content_s_start(&self) -> bool {
        let start_there = self.scroller_offset - self.before_region;
        start_there >= -LAYOUT_TOLERANCE
            && start_there + self.length <= self.region_length + LAYOUT_TOLERANCE
    }

    fn least_offset_that_shows_it(&self, is_first_stop: impl FnOnce() -> bool) -> f64 {
        let starts_before = self.before_region > LAYOUT_TOLERANCE;
        let ends_past = self.past_region > LAYOUT_TOLERANCE;
        if !starts_before && !ends_past {
            return self.scroller_offset;
        }
        if starts_before && self.shows_whole_from_the_content_s_start() && is_first_stop() {
            return 0.0;
        }
        let no_whole_pixel_to_spare = self.length + 1.0 > self.region_length;
        if starts_before || no_whole_pixel_to_spare {
            (self.scroller_offset - self.before_region + LAYOUT_TOLERANCE).floor()
        } else {
            (self.scroller_offset + self.past_region - LAYOUT_TOLERANCE).ceil()
        }
    }
}

impl NodeScroller {
    fn scroll_to(
        &self,
        control: Rect,
        region: Rect,
        is_first_stop: impl FnOnce() -> bool,
    ) -> ScrolledTo {
        let before = self.offset();
        let wanted = ControlInRegion::new(control, region, self.axis(), before)
            .least_offset_that_shows_it(is_first_stop);
        let (after, outcome) = if wanted.total_cmp(&before).is_eq() {
            (before, ScrollOutcome::Nothing)
        } else if self.is_placed() && !self.is_dragged() {
            self.jump_to(wanted);
            let after = self.offset();
            if after.total_cmp(&before).is_eq() {
                (after, ScrollOutcome::Nothing)
            } else {
                (after, ScrollOutcome::Moved)
            }
        } else {
            (wanted, ScrollOutcome::Waits)
        };
        let back = pixels_from_f64(before - after);
        ScrolledTo {
            rect: clipped_to(control.moved_by(self.axis().move_along(back)), region),
            outcome,
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Scrolls each scroll view around `control` inside this view, the innermost first, by the least that shows the
    /// whole control, or its start where it is longer than the scroll view, and to the content's start for the first
    /// of its `stops` where that shows it whole. One that an outer scroll view cuts away wholly moves only once it is
    /// laid out again where the outer one shows it, so the caller lays out and asks again until nothing moves, and one
    /// that lies out of the app area on its way to its place waits until some of it shows. One that a finger drags
    /// waits until the finger lets it go. A scroll view that another clipping view cuts off in part shows the control
    /// in the part of it left in sight, and one cut off wholly stays as it is.
    pub fn scroll_to_control(
        &self,
        control: ControlId,
        stops: &dyn Fn() -> Vec<ControlId>,
    ) -> Option<ScrolledTo> {
        if self.reach.is_out_of_reach() || (!self.holds.focusable_views && self.row_key.is_none()) {
            return None;
        }
        if self.holds_control(control) {
            let rect = self.described_rect_of(control);
            return Some(ScrolledTo {
                rect: rect.map_or(self.rect, |rect| moved_to_place(rect, self.rect.origin)),
                outcome: ScrollOutcome::Nothing,
            });
        }
        let mut inside =
            (self.children.iter()).find_map(|child| child.scroll_to_control(control, stops))?;
        if !self.clips_children() {
            return Some(inside);
        }
        let Some(scroller) =
            (self.scroller.as_ref()).filter(|scroller| has_area(scroller.in_sight()))
        else {
            inside.rect = clipped_to(inside.rect, self.rect);
            return Some(inside);
        };
        let in_sight = scroller.in_sight();
        let is_first_stop = || {
            (stops().into_iter())
                .find(|stop| (self.children.iter()).any(|child| child.holds_control_inside(*stop)))
                .is_some_and(|first| first == control)
        };
        let region = (self.list.as_ref())
            .and_then(|list| list.rect_between_rooms(self.rect).overlap(in_sight))
            .unwrap_or(in_sight);
        let scrolled_here = scroller.scroll_to(inside.rect, region, is_first_stop);
        if scrolled_here.outcome == ScrollOutcome::Moved
            && let Some(list) = &self.list
        {
            list.end_reveal();
        }
        Some(ScrolledTo {
            outcome: scrolled_here.outcome.max(inside.outcome),
            ..scrolled_here
        })
    }
}
