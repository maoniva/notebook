use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, PointerButton, PointerId};
use notebook_model::{BlockId, Selection};

use crate::Action;

/// How long a finger holds a note date before it is selected.
pub const NOTE_DATE_HOLD: Duration = Duration::from_millis(500);

/// How far a finger holding a note date may move, in pixels across or down, before it no longer holds it.
pub const NOTE_DATE_HOLD_SLOP: f32 = 10.0;

/// A finger's hold on a note date, which selects it after [`NOTE_DATE_HOLD`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteDateHold {
    held: Option<HeldNoteDate>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldNoteDate {
    first_block: BlockId,
    pointer: PointerId,
    pressed_at: Point,
    ends_at: HostTime,
}

impl NoteDateHold {
    /// The finger `pointer` touches down at `point` at `time`, on the note date above `first_block` or, with `None`,
    /// elsewhere. A hold by another finger ends.
    pub fn press(
        &mut self,
        first_block: Option<BlockId>,
        pointer: PointerId,
        point: Point,
        time: HostTime,
    ) {
        self.held = first_block
            .filter(|_| self.held.is_none())
            .map(|first_block| HeldNoteDate {
                first_block,
                pointer,
                pressed_at: point,
                ends_at: HostTime(time.0 + NOTE_DATE_HOLD),
            });
    }

    /// The finger `pointer` moves to `point`, which ends its hold further than [`NOTE_DATE_HOLD_SLOP`] from where it
    /// touched down.
    pub fn follow(&mut self, pointer: PointerId, point: Point) {
        self.held = self.held.filter(|held| {
            held.pointer != pointer
                || ((point.x - held.pressed_at.x).abs() <= NOTE_DATE_HOLD_SLOP
                    && (point.y - held.pressed_at.y).abs() <= NOTE_DATE_HOLD_SLOP)
        });
    }

    /// A finger lifts or is taken away, which ends the hold.
    pub const fn let_go(&mut self) {
        self.held = None;
    }

    /// The first block under the note date held, or `None` while there is no hold.
    #[must_use]
    pub fn first_block_under_the_note_date_held(&self) -> Option<BlockId> {
        self.held.map(|held| held.first_block)
    }

    /// When the hold selects the note date, or `None` while there is none.
    #[must_use]
    pub fn ends_at(&self) -> Option<HostTime> {
        self.held.map(|held| held.ends_at)
    }

    /// The action that selects the note date held, once at `time` the hold is long enough, which ends it.
    pub fn select_when_held(&mut self, time: HostTime) -> Option<Action> {
        let held = self.held.take_if(|held| held.ends_at <= time)?;
        Some(Action::Press {
            selection: Selection::of_note_date(held.first_block),
            button: PointerButton::Primary,
        })
    }
}
