use std::ops::Range;
use std::time::Duration;

use geometry::{Point, pixels_from_whole_u32};
use host_contract::{HostTime, ModifierKey, Modifiers, PointerButton};
use notebook_model::{Selection, TextPosition};
use notebook_view::NotebookView;

use crate::{Action, ClickCounting, DragScrolling, SELECTION_DRAG_SCROLL_SPEED, SelectingBy};

/// The text under the pointer, which selecting with the pointer asks of the laid out blocks.
pub trait TextUnitsAt {
    /// The stretch of text a press or a drag at `point` of the viewport selects, `by` character, word or block.
    fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<TextPosition>>;
    /// Whether `one` comes before `other` in the notebook.
    fn comes_before(&self, one: TextPosition, other: TextPosition) -> bool;
}

/// A press of the pointer on text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectingPress {
    /// Where it pressed, in the viewport.
    pub point: Point,
    /// The modifier keys held.
    pub modifiers: Modifiers,
    /// When it pressed, on the host's clock.
    pub time: HostTime,
    /// The platform's double click interval.
    pub double_click_interval: Duration,
}

/// Selecting with the pointer, from a press and the drag after it.
///
/// It counts presses into single, double and triple clicks, and drags by characters, words or blocks from the unit
/// it first pressed on, or on from a selection it extends with Shift. It keeps what is private to the gesture and gives back the actions that change the selection: [`Action::Press`]
/// for a press, [`Action::DragSelection`] as the drag moves the selection head and [`Action::ReleasePress`] as it is
/// released.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PointerSelecting {
    click_counting: ClickCounting,
    pressed: Option<Pressed>,
}

#[derive(Clone, Debug, PartialEq)]
struct Pressed {
    first_unit: Range<TextPosition>,
    by: SelectingBy,
    pointer: Point,
    scrolling: DragScrolling,
}

impl PointerSelecting {
    /// Starts selecting with `press` while the selection is `selection`, and gives the press's action: the caret,
    /// the word or the block under the pointer, as the clicks counted so far say, or `selection` extended to the
    /// pointer while Shift is held. It gives `None` where there is no text under the pointer.
    pub fn press(
        &mut self,
        press: SelectingPress,
        selection: Option<Selection>,
        units: &impl TextUnitsAt,
    ) -> Option<Action> {
        let extended = selection.filter(|_| press.modifiers.contains(ModifierKey::Shift));
        let by = if extended.is_some() {
            self.click_counting.forget();
            SelectingBy::Character
        } else {
            self.click_counting
                .press(press.point, press.time, press.double_click_interval)
        };
        let unit = units.text_unit_at(press.point, by)?;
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
        self.pressed = Some(Pressed {
            first_unit,
            by,
            pointer: press.point,
            scrolling: DragScrolling::new(SELECTION_DRAG_SCROLL_SPEED),
        });
        Some(Action::Press {
            selection,
            by,
            button: PointerButton::Primary,
        })
    }

    /// Whether a press is down.
    #[must_use]
    pub const fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    /// The pointer moves to `point`, in the viewport, while a press is down.
    pub const fn follow(&mut self, point: Point) {
        if let Some(pressed) = self.pressed.as_mut() {
            pressed.pointer = point;
        }
    }

    /// The action that puts the selection head under the pointer, held within the viewport of `viewport_height`,
    /// while a press is down: from the first unit's end to the unit under the pointer when it comes before the first
    /// unit, and from the first unit's start to its end otherwise. It gives `None` when that is `selection`.
    #[must_use]
    pub fn selection_under_pointer(
        &self,
        selection: Option<Selection>,
        units: &impl TextUnitsAt,
        viewport_height: u32,
    ) -> Option<Action> {
        let pressed = self.pressed.as_ref()?;
        let bottom = pixels_from_whole_u32(viewport_height.saturating_sub(1));
        let point = Point::new(pressed.pointer.x, pressed.pointer.y.clamp(0.0, bottom));
        let unit = units.text_unit_at(point, pressed.by)?;
        let under_pointer = if units.comes_before(unit.start, pressed.first_unit.start) {
            Selection {
                anchor: pressed.first_unit.end,
                head: unit.start,
            }
        } else {
            Selection {
                anchor: pressed.first_unit.start,
                head: unit.end,
            }
        };
        (selection != Some(under_pointer)).then_some(Action::DragSelection(under_pointer))
    }

    /// Scrolls the viewport of `view` toward the pointer at `time` while it is past an edge with a press down.
    pub fn scroll_past_edge(&mut self, view: &mut NotebookView, time: HostTime) {
        if let Some(pressed) = self.pressed.as_mut() {
            let distance_past = distance_past_viewport(pressed.pointer, view.viewport_height());
            pressed.scrolling.follow(view, distance_past, time);
        }
    }

    /// Whether scrolling past an edge goes on, so that another frame is wanted.
    #[must_use]
    pub fn scrolls_past_edge(&self, view: &NotebookView) -> bool {
        self.pressed.as_ref().is_some_and(|pressed| {
            DragScrolling::goes_on(
                view,
                distance_past_viewport(pressed.pointer, view.viewport_height()),
            )
        })
    }

    /// A press of the secondary button, a right-click, at `point` while the selection is `selection`. Inside a
    /// selection that holds characters it gives [`Action::ShowToolbar`], keeping the selection; elsewhere a
    /// secondary [`Action::Press`] of a caret there. It forgets the clicks counted, and gives `None` where there is
    /// no text under the pointer.
    pub fn press_secondary(
        &mut self,
        point: Point,
        selection: Option<Selection>,
        units: &impl TextUnitsAt,
    ) -> Option<Action> {
        let position = units.text_unit_at(point, SelectingBy::Character)?.start;
        self.click_counting.forget();
        if selection.is_some_and(|selection| holds_position(selection, position, units)) {
            return Some(Action::ShowToolbar);
        }
        Some(Action::Press {
            selection: Selection::caret(position),
            by: SelectingBy::Character,
            button: PointerButton::Secondary,
        })
    }

    /// The press is released, and gives [`Action::ReleasePress`] when one was down.
    pub const fn release(&mut self) -> Option<Action> {
        match self.pressed.take() {
            Some(_) => Some(Action::ReleasePress),
            None => None,
        }
    }

    /// The press is cancelled, and gives no action.
    pub const fn cancel(&mut self) {
        self.pressed = None;
    }
}

fn holds_position(selection: Selection, position: TextPosition, units: &impl TextUnitsAt) -> bool {
    if selection.is_caret() {
        return false;
    }
    let (start, end) = if units.comes_before(selection.head, selection.anchor) {
        (selection.head, selection.anchor)
    } else {
        (selection.anchor, selection.head)
    };
    !units.comes_before(position, start) && !units.comes_before(end, position)
}

fn distance_past_viewport(pointer: Point, viewport_height: u32) -> f32 {
    let bottom = pixels_from_whole_u32(viewport_height);
    if pointer.y < 0.0 {
        pointer.y
    } else if pointer.y > bottom {
        pointer.y - bottom
    } else {
        0.0
    }
}
