use std::ops::Range;

use geometry::{Point, pixels_from_whole_u32};
use host_contract::{ModifierKey, Modifiers};
use notebook_model::{Selection, TextPosition};

use crate::{DragScrolling, SelectingBy};

/// A selection a pointer makes by pressing and dragging: by characters, words or blocks from the unit it first
/// pressed on, or on from a selection it extends with Shift.
#[derive(Clone, Debug, PartialEq)]
pub struct PointerSelecting {
    first_unit: Range<TextPosition>,
    by: SelectingBy,
    pointer: Point,
    scrolling: DragScrolling,
}

impl PointerSelecting {
    /// The selection a press with `modifiers` extends: `selection` while Shift is held, and otherwise none, so the
    /// press starts a new one.
    #[must_use]
    pub fn extended(selection: Option<Selection>, modifiers: Modifiers) -> Option<Selection> {
        selection.filter(|_| modifiers.contains(ModifierKey::Shift))
    }

    /// Starts selecting with a press at `point` on `unit`, the unit selected `by` there, and gives the selection
    /// the press makes: the unit, or `extended` with its selection head moved to the unit's start.
    #[must_use]
    pub fn start(
        point: Point,
        unit: Range<TextPosition>,
        by: SelectingBy,
        extended: Option<Selection>,
    ) -> (Self, Selection) {
        let (selection, first_unit) = match extended {
            Some(extended) => (
                Selection {
                    anchor: extended.anchor,
                    head: unit.start,
                },
                extended.anchor..extended.anchor,
            ),
            None => (
                Selection {
                    anchor: unit.start,
                    head: unit.end,
                },
                unit,
            ),
        };
        let selecting = Self {
            first_unit,
            by,
            pointer: point,
            scrolling: DragScrolling::default(),
        };
        (selecting, selection)
    }

    /// The pointer moves to `point`, in the viewport.
    pub const fn follow(&mut self, point: Point) {
        self.pointer = point;
    }

    /// Where the pointer is, in the viewport.
    #[must_use]
    pub const fn pointer(&self) -> Point {
        self.pointer
    }

    /// The unit it selects by.
    #[must_use]
    pub const fn by(&self) -> SelectingBy {
        self.by
    }

    /// The selection with the pointer over `unit`: from the first unit's end to the unit's start when the unit
    /// comes before the first unit, as `before_first` says, and from the first unit's start to the unit's end
    /// otherwise.
    #[must_use]
    pub const fn selection_to(&self, unit: Range<TextPosition>, before_first: bool) -> Selection {
        if before_first {
            Selection {
                anchor: self.first_unit.end,
                head: unit.start,
            }
        } else {
            Selection {
                anchor: self.first_unit.start,
                head: unit.end,
            }
        }
    }

    /// Where the first unit starts, which a unit the pointer is over is compared with.
    #[must_use]
    pub const fn first_unit_start(&self) -> TextPosition {
        self.first_unit.start
    }

    /// How far the pointer is past the viewport of `viewport_height`, above it when negative, which scrolls while
    /// selecting.
    #[must_use]
    pub fn distance_past_viewport(&self, viewport_height: u32) -> f32 {
        let y = self.pointer.y;
        let bottom = pixels_from_whole_u32(viewport_height);
        if y < 0.0 {
            y
        } else if y > bottom {
            y - bottom
        } else {
            0.0
        }
    }

    /// The scrolling the selection's drag keeps going while the pointer is past the viewport.
    pub const fn scrolling(&mut self) -> &mut DragScrolling {
        &mut self.scrolling
    }
}
