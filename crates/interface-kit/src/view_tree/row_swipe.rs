use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HostTime, PointerEvent, PointerId};
use reactive_values::Reactive;

use crate::centring::centred_start;
use crate::picture::Picture;
use crate::spring_value::SpringValue;
use crate::theme::Theme;
use crate::view_tree::leaf::DrawContext;

const SWIPE_START: f32 = 12.0;
const PICTURE_SHOWS_PAST: f32 = 36.0;
const SWIPE_ACTS_PAST: f32 = 92.0;
const PAST_THRESHOLD_SHARE: f32 = 0.35;
const RETURN_STILL_DISTANCE: f64 = 0.1;

/// What a finger's swipe to the right on a list's row uncovers, and the action letting go past its threshold sends.
#[derive(Debug)]
pub struct RowSwipe<A> {
    /// What it does, said as the picture shows.
    pub label: &'static str,
    /// What shows in the room the row moves out of.
    pub picture: Picture,
    /// The action letting go past the threshold sends, given the row's key.
    pub action: fn(u64) -> A,
}

impl<A> Clone for RowSwipe<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for RowSwipe<A> {}

/// A row as a swipe moves it, for the list's drawing and its rows' places: its key, its place among the rows unmoved,
/// how far it has moved, whether letting go now acts, and what its swipe shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipeShown {
    pub key: u64,
    pub row: Rect,
    pub travel: f32,
    pub armed: bool,
    pub label: &'static str,
    pub picture: Picture,
}

impl SwipeShown {
    /// Where the swipe's picture lies, in the list's content, while the row has moved far enough to show it.
    pub fn picture_place(&self) -> Option<Rect> {
        if self.travel <= PICTURE_SHOWS_PAST {
            return None;
        }
        let side = f32::from(Theme::LIGHT.sizes.list_swipe_picture_size);
        Some(Rect::new(
            Point::new(
                centred_start(self.row.origin.x, self.travel, side),
                centred_start(self.row.origin.y, self.row.size.height, side),
            ),
            Size::new(side, side),
        ))
    }
}

/// The row a swipe moves, or none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowMoved(pub Option<SwipeShown>);

/// Draws the picture of the row a swipe moves, in the room it uncovers, destructive once letting go acts.
pub fn draw_swipe_picture(shown: &RowMoved, _: &DrawContext, display_list: &mut DisplayList) {
    let RowMoved(Some(shown)) = shown else {
        return;
    };
    let Some(place) = shown.picture_place() else {
        return;
    };
    let theme = Theme::LIGHT;
    let colour = if shown.armed {
        theme.destructive
    } else {
        theme.secondary_ink
    };
    shown.picture.draw(place, colour, display_list);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Swiping {
    key: u64,
    row: Rect,
    pointer: PointerId,
    down_at: Point,
    finger_travel: f32,
    started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct RowReturn {
    key: u64,
    row: Rect,
    travel: SpringValue,
}

/// A list's swipe of a row by a finger, and the row's spring back once it is let go: the row follows the finger once
/// it has gone 12 to the right, further sideways than up or down, and past 92 follows only 0.35 of the finger's
/// further distance.
pub struct RowSwiping {
    shown: Reactive<RowMoved>,
    look: Cell<Option<(&'static str, Picture)>>,
    swiping: Cell<Option<Swiping>>,
    row_return: Cell<Option<RowReturn>>,
}

impl RowSwiping {
    /// Made while the list is set up, in its scope.
    pub fn new() -> Self {
        Self {
            shown: Reactive::new_for_kit("row swipe", RowMoved(None)),
            look: Cell::new(None),
            swiping: Cell::new(None),
            row_return: Cell::new(None),
        }
    }

    pub const fn shown(&self) -> Reactive<RowMoved> {
        self.shown
    }

    pub fn set_look(&self, label: &'static str, picture: Picture) {
        self.look.set(Some((label, picture)));
    }

    /// How far the row of `key` is moved right, read without tracking, for its place.
    pub fn travel_of(&self, key: u64) -> f32 {
        self.shown
            .get_untracked_for_kit()
            .0
            .filter(|shown| shown.key == key)
            .map_or(0.0, |shown| shown.travel)
    }

    /// Whether a finger swipes a row now.
    pub fn swipes(&self) -> bool {
        self.swiping.get().is_some_and(|swiping| swiping.started)
    }

    /// Whether the finger of `pointer` holds a row that can be swiped and has moved to its right further than up or
    /// down, so that its move is the row's swipe and not a pan of what lies under the list.
    pub fn finger_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.swiping.get().is_some_and(|swiping| {
            swiping.pointer == pointer.pointer && {
                let across = pointer.position.x - swiping.down_at.x;
                let along = pointer.position.y - swiping.down_at.y;
                swiping.started || (across > 0.0 && across > along.abs())
            }
        })
    }

    /// A finger went down on the row of `key`, which lies at `row` among the rows.
    pub fn begin(&self, key: u64, row: Rect, pointer: &PointerEvent) {
        self.swiping.set(Some(Swiping {
            key,
            row,
            pointer: pointer.pointer,
            down_at: pointer.position,
            finger_travel: 0.0,
            started: false,
        }));
    }

    /// Follows the finger, and gives the haptic of letting go coming to act or ceasing to.
    pub fn follow(&self, pointer: &PointerEvent) -> Option<Haptic> {
        let leans = self.finger_leans_into_swipe(pointer);
        let mut swiping = self
            .swiping
            .get()
            .filter(|swiping| swiping.pointer == pointer.pointer)?;
        let across = pointer.position.x - swiping.down_at.x;
        if !swiping.started {
            let moved_away = across.abs() > SWIPE_START
                || (pointer.position.y - swiping.down_at.y).abs() > SWIPE_START;
            if !leans {
                if moved_away {
                    self.swiping.set(None);
                }
                return None;
            }
            if across <= SWIPE_START {
                return None;
            }
            swiping.started = true;
            self.row_return.set(None);
        }
        let armed_before = swiping.finger_travel > SWIPE_ACTS_PAST;
        swiping.finger_travel = (across - SWIPE_START).max(0.0);
        let armed = swiping.finger_travel > SWIPE_ACTS_PAST;
        self.swiping.set(Some(swiping));
        self.show(
            swiping.key,
            swiping.row,
            row_travel(swiping.finger_travel),
            armed,
        );
        match (armed_before, armed) {
            (false, true) => Some(Haptic::Armed),
            (true, false) => Some(Haptic::Disarmed),
            _ => None,
        }
    }

    /// Ends the swipe of `pointer`, starting the row's spring back, and gives the key of the row whose swipe acts:
    /// lifted past the threshold.
    pub fn end(&self, pointer: &PointerEvent, lifted: bool, time: HostTime) -> Option<u64> {
        let swiping = self
            .swiping
            .take()
            .filter(|swiping| swiping.pointer == pointer.pointer && swiping.started)?;
        let mut travel = SpringValue::at_rest(f64::from(row_travel(swiping.finger_travel)));
        travel.head_for(0.0, time, Theme::LIGHT.row_return_spring);
        self.row_return.set(Some(RowReturn {
            key: swiping.key,
            row: swiping.row,
            travel,
        }));
        self.show(
            swiping.key,
            swiping.row,
            row_travel(swiping.finger_travel),
            false,
        );
        (lifted && swiping.finger_travel > SWIPE_ACTS_PAST).then_some(swiping.key)
    }

    /// Lets go of a swipe that has not started, as a press elsewhere does.
    pub fn forget_unstarted(&self) {
        if !self.swipes() {
            self.swiping.set(None);
        }
    }

    /// Moves the row's spring back on to `time`.
    pub fn advance(&self, time: HostTime) {
        let Some(row_return) = self.row_return.get() else {
            return;
        };
        let spring = Theme::LIGHT.row_return_spring;
        if row_return
            .travel
            .is_still(time, spring, RETURN_STILL_DISTANCE)
        {
            self.row_return.set(None);
            self.shown.set(RowMoved(None));
            return;
        }
        let travel = geometry::pixels_from_f64(row_return.travel.value(time, spring));
        self.show(row_return.key, row_return.row, travel, false);
    }

    /// Whether no row springs back.
    pub const fn is_still(&self) -> bool {
        self.row_return.get().is_none()
    }

    fn show(&self, key: u64, row: Rect, travel: f32, armed: bool) {
        let Some((label, picture)) = self.look.get() else {
            return;
        };
        self.shown.set(RowMoved(Some(SwipeShown {
            key,
            row,
            travel,
            armed,
            label,
            picture,
        })));
    }
}

fn row_travel(finger_travel: f32) -> f32 {
    if finger_travel < SWIPE_ACTS_PAST {
        finger_travel
    } else {
        (finger_travel - SWIPE_ACTS_PAST).mul_add(PAST_THRESHOLD_SHARE, SWIPE_ACTS_PAST)
    }
}
