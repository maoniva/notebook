use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HostTime, PointerEvent, PointerId, PointerKind};

use super::{List, ListActivation};
use crate::SpringValue;

/// How far a finger moves to the right before a row follows it.
const SWIPE_START: f32 = 12.0;
/// How far a row moves before its picture shows in the room it uncovers.
const PICTURE_SHOWS_PAST: f32 = 36.0;
/// How far a row moves before letting go acts.
const SWIPE_ACTS_PAST: f32 = 92.0;
/// The share of the finger's distance past [`SWIPE_ACTS_PAST`] that the row follows.
const PAST_THRESHOLD_SHARE: f32 = 0.35;
/// How close to its place a row springing back counts as there.
const RETURN_STILL_DISTANCE: f64 = 0.1;

/// A finger's swipe of a row, from where the finger went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RowSwipe {
    row: usize,
    pointer: PointerId,
    down_at: Point,
    finger_travel: f32,
    started: bool,
}

/// A row springing back to its place after a swipe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RowReturn {
    row: usize,
    travel: SpringValue,
    travel_at_last_advance: f32,
}

impl List {
    /// Whether a finger swipes a row now, so that nothing else, such as a strip of sidebars, takes it.
    #[must_use]
    pub fn swipes(&self) -> bool {
        self.swipe.is_some_and(|swipe| swipe.started)
    }

    /// Whether the finger of `pointer` holds a row that can be swiped and has moved to the right of where it went
    /// down, further than up or down, so that its move is the row's swipe and not a pan of what lies under the list.
    #[must_use]
    pub fn finger_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.swipe.is_some_and(|swipe| {
            swipe.pointer == pointer.pointer && {
                let (across, along) = (
                    pointer.position.x - swipe.down_at.x,
                    pointer.position.y - swipe.down_at.y,
                );
                swipe.started || (across > 0.0 && across > along.abs())
            }
        })
    }

    pub(super) fn begin_swipe_at(&mut self, row: usize, pointer: &PointerEvent) {
        let can_swipe = pointer.kind == PointerKind::Finger
            && self
                .built
                .get(&row)
                .is_some_and(|built| built.row.swipe.is_some());
        self.swipe = can_swipe.then_some(RowSwipe {
            row,
            pointer: pointer.pointer,
            down_at: pointer.position,
            finger_travel: 0.0,
            started: false,
        });
    }

    /// Follows the finger of a swipe, starting it once the finger has gone [`SWIPE_START`] to the right and further
    /// sideways than up or down, and says the haptic a crossing of [`SWIPE_ACTS_PAST`] asks for.
    pub(super) fn follow_swipe(&mut self, pointer: &PointerEvent) -> Option<Haptic> {
        let leans = self.finger_leans_into_swipe(pointer);
        let swipe = self.swipe.as_mut()?;
        if swipe.pointer != pointer.pointer {
            return None;
        }
        let across = pointer.position.x - swipe.down_at.x;
        if !swipe.started {
            if !leans {
                if across.abs() > SWIPE_START
                    || (pointer.position.y - swipe.down_at.y).abs() > SWIPE_START
                {
                    self.swipe = None;
                }
                return None;
            }
            if across <= SWIPE_START {
                return None;
            }
            swipe.started = true;
            self.held = None;
            self.row_return = None;
        }
        let armed_before = swipe.finger_travel > SWIPE_ACTS_PAST;
        swipe.finger_travel = (across - SWIPE_START).max(0.0);
        let armed = swipe.finger_travel > SWIPE_ACTS_PAST;
        match (armed_before, armed) {
            (false, true) => Some(Haptic::Armed),
            (true, false) => Some(Haptic::Disarmed),
            _ => None,
        }
    }

    /// Ends a swipe as its finger lifts or is cancelled: past [`SWIPE_ACTS_PAST`] a lift answers `Swiped`, and the row
    /// springs back to its place either way.
    pub(super) fn end_swipe(
        &mut self,
        pointer: &PointerEvent,
        lifted: bool,
        time: HostTime,
    ) -> Option<ListActivation> {
        let swipe = self
            .swipe
            .take()
            .filter(|swipe| swipe.pointer == pointer.pointer && swipe.started)?;
        let mut travel = SpringValue::at_rest(f64::from(row_travel(swipe.finger_travel)));
        travel.head_for(0.0, time, self.theme.row_return_spring);
        self.row_return = Some(RowReturn {
            row: swipe.row,
            travel,
            travel_at_last_advance: row_travel(swipe.finger_travel),
        });
        (lifted && swipe.finger_travel > SWIPE_ACTS_PAST).then_some(ListActivation::Swiped(swipe.row))
    }

    pub(super) fn advance_row_return(&mut self, time: HostTime) {
        let spring = self.theme.row_return_spring;
        if let Some(row_return) = self.row_return.as_mut() {
            row_return.travel_at_last_advance =
                geometry::pixels_from_f64(row_return.travel.value(time, spring));
            if row_return
                .travel
                .is_still(time, spring, RETURN_STILL_DISTANCE)
            {
                self.row_return = None;
            }
        }
    }

    pub(super) fn row_return_is_still(&self, time: HostTime) -> bool {
        self.row_return.is_none_or(|row_return| {
            row_return
                .travel
                .is_still(time, self.theme.row_return_spring, RETURN_STILL_DISTANCE)
        })
    }

    pub(super) fn swiped_travel(&self) -> Option<f32> {
        self.swipe.map(|swipe| self.travel_of(swipe.row))
    }

    pub(super) const fn row_moves(&self) -> bool {
        self.row_return.is_some()
    }

    /// How far `row` is drawn to the right of its place, by a swipe or springing back from one.
    pub(super) fn travel_of(&self, row: usize) -> f32 {
        if let Some(swipe) = self.swipe.filter(|swipe| swipe.row == row && swipe.started) {
            return row_travel(swipe.finger_travel);
        }
        self.row_return
            .filter(|row_return| row_return.row == row)
            .map_or(0.0, |row_return| row_return.travel_at_last_advance)
    }

    /// Where the picture a swipe uncovers lies, in the middle of the room the row has moved out of, once that room is
    /// wide enough, and whether letting go now acts.
    pub(super) fn swipe_picture_place(&self, row: usize, rect: Rect) -> Option<(Rect, bool)> {
        let travel = self.travel_of(row);
        if travel <= PICTURE_SHOWS_PAST {
            return None;
        }
        let side = f32::from(self.theme.sizes.list_swipe_picture_size);
        let armed = self
            .swipe
            .is_some_and(|swipe| swipe.row == row && swipe.finger_travel > SWIPE_ACTS_PAST);
        Some((
            Rect::new(
                Point::new(
                    (rect.origin.x + (travel - side) / 2.0).round(),
                    (rect.origin.y + (rect.size.height - side) / 2.0).round(),
                ),
                Size::new(side, side),
            ),
            armed,
        ))
    }

    pub(super) fn moved_by_swipe(&self, row: usize, rect: Rect) -> Rect {
        Rect::new(
            Point::new(rect.origin.x + self.travel_of(row), rect.origin.y),
            rect.size,
        )
    }

    pub(super) fn describe_swipe_picture(
        &self,
        (row, row_id, visible): (usize, crate::ControlId, Rect),
        descriptions: &mut crate::ControlDescriptions,
    ) {
        let (Some(rect), Some(built)) = (self.row_rect(row), self.built.get(&row)) else {
            return;
        };
        let (Some((place, armed)), Some(swipe)) =
            (self.swipe_picture_place(row, rect), built.row.swipe.as_ref())
        else {
            return;
        };
        descriptions.push(crate::ControlDescription {
            id: crate::ControlId::new("list swipe", built.row.key),
            parent: Some(row_id),
            role: crate::Role::Text,
            label: swipe.label.clone(),
            value: None,
            rect: super::describing::clipped(place, visible),
            states: crate::ControlStates::NONE.with_if(crate::ControlState::Destructive, armed),
            place_in_set: None,
            problem: None,
        });
    }

    pub(super) fn draw_swipe_picture(&self, row: usize, rect: Rect, items: &mut DisplayList) {
        let (Some((place, armed)), Some(built)) =
            (self.swipe_picture_place(row, rect), self.built.get(&row))
        else {
            return;
        };
        let Some(swipe) = built.row.swipe.as_ref() else {
            return;
        };
        let colour = if armed {
            self.theme.destructive
        } else {
            self.theme.secondary_ink
        };
        swipe.picture.draw(place, colour, items);
    }
}

fn row_travel(finger_travel: f32) -> f32 {
    if finger_travel < SWIPE_ACTS_PAST {
        finger_travel
    } else {
        (finger_travel - SWIPE_ACTS_PAST).mul_add(PAST_THRESHOLD_SHARE, SWIPE_ACTS_PAST)
    }
}

/// What a finger's swipe to the right uncovers on a row that can be swiped, and what letting go past its threshold
/// does, as its label.
#[derive(Clone, Debug, PartialEq)]
pub struct RowSwipeAction {
    /// What it does, said as the picture shows.
    pub label: String,
    /// What shows in the room the row moves out of.
    pub picture: crate::Picture,
}
