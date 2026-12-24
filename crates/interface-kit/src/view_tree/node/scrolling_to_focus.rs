use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::ScrollAxis;

use crate::describing::{ControlId, clipped_to, moved_to_place};
use crate::kit_scroller::axis::AlongAxis;
use crate::view_tree::node::Node;
use crate::view_tree::node::scrolling::NodeScroller;

const LAYOUT_TOLERANCE: f64 = 0.01;

/// Where a control is once the scroll views inside a view have scrolled to it, in the app area, and whether one of them
/// moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrolledTo {
    rect: Rect,
    pub moved: bool,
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
        let (after, moved) = if self.is_placed() && wanted.total_cmp(&before).is_ne() {
            self.jump_to(wanted);
            let after = self.offset();
            (after, after.total_cmp(&before).is_ne())
        } else {
            (wanted, false)
        };
        let back = pixels_from_f64(before - after);
        ScrolledTo {
            rect: clipped_to(control.moved_by(self.axis().move_along(back)), region),
            moved,
        }
    }
}

/// The sight of a view that nothing around it cuts off.
pub const UNLIMITED_SIGHT: Rect = Rect::new(
    Point::new(-f32::MAX / 2.0, -f32::MAX / 2.0),
    Size::new(f32::MAX, f32::MAX),
);

const fn unlimited_along(axis: ScrollAxis, sight: Rect) -> Rect {
    match axis {
        ScrollAxis::Horizontal => Rect::new(
            Point::new(UNLIMITED_SIGHT.origin.x, sight.origin.y),
            Size::new(UNLIMITED_SIGHT.size.width, sight.size.height),
        ),
        ScrollAxis::Vertical => Rect::new(
            Point::new(sight.origin.x, UNLIMITED_SIGHT.origin.y),
            Size::new(sight.size.width, UNLIMITED_SIGHT.size.height),
        ),
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Scrolls each scroll view around `control` inside this view, the innermost first, by the least that shows the
    /// whole control, or its start where it is longer than the scroll view, and to the content's start for the first
    /// of its `stops` where that shows it whole. One that an outer scroll view cuts away wholly moves only once it is
    /// laid out again where the outer one shows it, so the caller lays out and asks again until nothing moves. A scroll
    /// view that another clipping view cuts off in part shows the control in the part of it left in `sight`.
    pub fn scroll_to_control(
        &self,
        control: ControlId,
        sight: Rect,
        stops: &dyn Fn() -> Vec<ControlId>,
    ) -> Option<ScrolledTo> {
        if self.is_hidden() || (!self.holds.focusable_views && self.row_key.is_none()) {
            return None;
        }
        if self.holds_control(control) {
            let rect = self.described_rect_of(control);
            return Some(ScrolledTo {
                rect: rect.map_or(self.rect, |rect| moved_to_place(rect, self.rect.origin)),
                moved: false,
            });
        }
        let sight = if self.clips_children() {
            clipped_to(self.rect, sight)
        } else {
            sight
        };
        let sight_inside = (self.scroller.as_ref())
            .map_or(sight, |scroller| unlimited_along(scroller.axis(), sight));
        let inside = (self.children.iter())
            .find_map(|child| child.scroll_to_control(control, sight_inside, stops))?;
        let Some(scroller) = &self.scroller else {
            return Some(ScrolledTo {
                rect: clipped_to(inside.rect, sight),
                ..inside
            });
        };
        let is_first_stop = || {
            (stops().into_iter())
                .find(|stop| (self.children.iter()).any(|child| child.holds_control_inside(*stop)))
                .is_some_and(|first| first == control)
        };
        let region = (self.list.as_ref())
            .and_then(|list| list.rect_between_rooms(self.rect).overlap(sight))
            .unwrap_or(sight);
        let scrolled_here = scroller.scroll_to(inside.rect, region, is_first_stop);
        if scrolled_here.moved
            && let Some(list) = &self.list
        {
            list.end_reveal();
        }
        Some(ScrolledTo {
            moved: scrolled_here.moved || inside.moved,
            ..scrolled_here
        })
    }
}
