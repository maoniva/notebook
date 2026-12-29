use std::time::Duration;

use geometry::{WHOLE_SHARE, whole_count_nearest};
use host_contract::{HostTime, PointerEvent, PointerId, PointerKind, PointerPhase};
use notebook_view::NotebookView;

const TEXT_EASING_TIME: Duration = Duration::from_millis(250);

/// The text easing to where it lies with less of an on-screen keyboard or of a platform sheet, or with none, fast at first and slowing to a
/// stop.
///
/// Two things would move it in one step: the margins held while the keyboard was up being given up, and the viewport
/// stopping sooner at the notebook view's end as the room kept there for the keyboard or the sheet goes. This keeps what is left of
/// both. Any finger that is down or drags the notebook view stops the easing where it is, so that the text follows the
/// finger alone, and what is left eases over the whole time again once the last has let go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EasingText {
    margins: LeftToEase,
    room_past_end: LeftToEase,
    fingers_down: Vec<PointerId>,
}

impl EasingText {
    /// Follows a move of the keyboard at `time`, which leaves `room_below_last_note` to be kept in `view`. While
    /// `keyboard_up`, margins are held.
    pub fn follow_keyboard(
        &mut self,
        view: &mut NotebookView,
        keyboard_up: bool,
        room_below_last_note: u32,
        time: HostTime,
    ) {
        self.margins = LeftToEase::default();
        if keyboard_up {
            view.hold_margins();
        } else {
            view.keep_share_of_held_margins(WHOLE_SHARE);
            if view.has_held_margins() {
                self.margins = LeftToEase::from_time(f64::from(WHOLE_SHARE), time);
            }
        }
        self.follow_room_below_last_note(view, room_below_last_note, time);
    }

    /// Follows a change at `time` of the room to be kept in `view`, such as for a platform sheet that came or went. The
    /// viewport stays where it is at first.
    pub fn follow_room_below_last_note(
        &mut self,
        view: &mut NotebookView,
        room_below_last_note: u32,
        time: HostTime,
    ) {
        let past_end = view.set_room_below_last_note_keeping_viewport(room_below_last_note);
        self.room_past_end = LeftToEase::from_time(f64::from(past_end), time);
    }

    /// Leaves nothing to ease, for a notebook view opened anew. The fingers that are down stay so.
    pub fn leave_nothing_to_ease(&mut self) {
        self.margins = LeftToEase::default();
        self.room_past_end = LeftToEase::default();
    }

    /// Follows a finger going down or letting go, wherever it is and whatever takes its touch. Says whether it did
    /// either.
    pub fn follow_finger(&mut self, pointer: &PointerEvent) -> bool {
        if pointer.kind != PointerKind::Finger {
            return false;
        }
        match pointer.phase {
            PointerPhase::Down if !self.fingers_down.contains(&pointer.pointer) => {
                self.fingers_down.push(pointer.pointer);
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                self.fingers_down.retain(|down| *down != pointer.pointer);
            }
            _ => return false,
        }
        true
    }

    /// Moves the text in `view` on to `time`, unless a finger is down or `dragged` says one drags the notebook view.
    /// Says whether it needs another frame.
    pub fn advance(&mut self, view: &mut NotebookView, dragged: bool, time: HostTime) -> bool {
        if self.is_over() {
            return false;
        }
        if dragged || !self.fingers_down.is_empty() {
            self.margins.since = None;
            self.room_past_end.since = None;
            return false;
        }
        if let Some(share) = self.margins.advance(time) {
            view.keep_share_of_held_margins(share);
        }
        if let Some(room) = self.room_past_end.advance(time) {
            view.set_room_past_end(room);
        }
        !self.is_over()
    }

    /// Whether the text is where it goes.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.margins.is_over() && self.room_past_end.is_over()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LeftToEase {
    at_start: f64,
    left: f64,
    since: Option<HostTime>,
}

impl LeftToEase {
    const fn from_time(left: f64, time: HostTime) -> Self {
        Self {
            at_start: left,
            left,
            since: Some(time),
        }
    }

    const fn is_over(&self) -> bool {
        self.left <= 0.0
    }

    fn advance(&mut self, time: HostTime) -> Option<u32> {
        if self.is_over() {
            return None;
        }
        let Some(since) = self.since else {
            *self = Self::from_time(self.left, time);
            return None;
        };
        let elapsed = time.0.saturating_sub(since.0);
        let share_of_time_left = TEXT_EASING_TIME
            .saturating_sub(elapsed)
            .div_duration_f64(TEXT_EASING_TIME);
        self.left = self.at_start * share_of_time_left.powi(3);
        Some(u32::try_from(whole_count_nearest(self.left)).unwrap_or(u32::MAX))
    }
}
