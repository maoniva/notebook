use std::ops::Range;
use std::time::Duration;

use geometry::{Point, pixels_from_whole_u32};
use host_contract::{HostTime, ModifierKey, Modifiers, PointerButton};
use notebook_model::{BlockId, Selection, SelectionEnd};
use notebook_view::NotebookView;

use crate::{
    Action, CLICK_DISTANCE, ClickCounting, DragScrolling, SELECTION_DRAG_SCROLL_SPEED, SelectingBy,
};

/// The text and the note dates under the pointer, which selecting with the pointer asks of the notebook view as laid
/// out.
pub trait TextUnitsAt {
    /// The stretch of text a press or a drag at `point` of the viewport selects, `by` character, word or block. On the
    /// words of a note date it is that note date, from its start to its note's first text position.
    fn text_unit_at(&self, point: Point, by: SelectingBy) -> Option<Range<SelectionEnd>>;
    /// The word whose characters are drawn at `point` of the viewport, or the note date whose words are, and `None` on
    /// a space and on paper, also beside the text.
    fn word_drawn_at(&self, point: Point) -> Option<Range<SelectionEnd>>;
    /// Whether characters of `text` are drawn at `point` of the viewport, in the block at its height.
    fn text_is_drawn_at(&self, point: Point, text: &Range<SelectionEnd>) -> bool;
    /// Whether `one` comes before `other` in the notebook.
    fn comes_before(&self, one: SelectionEnd, other: SelectionEnd) -> bool;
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

/// Where a right-click on text lay, which says whether the selection stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightClicked {
    /// On the selection, which stays.
    OnSelection,
    /// Elsewhere, with what it selects.
    Elsewhere(Selection),
}

impl RightClicked {
    /// What it does: [`Action::HideToolbar`] alone on the selection, and elsewhere a secondary [`Action::Press`].
    #[must_use]
    pub const fn action(self) -> Action {
        match self {
            Self::OnSelection => Action::HideToolbar,
            Self::Elsewhere(selection) => Action::Press {
                selection,
                button: PointerButton::Secondary,
            },
        }
    }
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
    first_unit: Range<SelectionEnd>,
    by: SelectingBy,
    pointer: Point,
    scrolling: DragScrolling,
    clicked_note_date_at: Option<Point>,
    dragged: bool,
}

impl PointerSelecting {
    /// Starts selecting with `press` while the selection is `selection`, and gives the press's action: the caret,
    /// the word or the block under the pointer, as the clicks counted so far say, or `selection` extended to the
    /// pointer while Shift is held. A double click on a note date selects it, and a single click there gives `None`
    /// and selects it once the pointer moves [`CLICK_DISTANCE`] from it. It gives `None` too where there is no text
    /// under the pointer.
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
        let clicks_a_note_date =
            extended.is_none() && by == SelectingBy::Character && unit.start.is_note_date_start();
        let (selection, first_unit) = match extended {
            Some(extended) => (
                Selection {
                    anchor: extended.anchor,
                    head: if units.comes_before(unit.start, extended.anchor) {
                        unit.start
                    } else {
                        unit.end
                    },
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
            clicked_note_date_at: clicks_a_note_date.then_some(press.point),
            dragged: false,
        });
        (!clicks_a_note_date).then_some(Action::Press {
            selection,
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
            if let Some(clicked) = pressed.clicked_note_date_at
                && ((point.x - clicked.x).abs() > CLICK_DISTANCE
                    || (point.y - clicked.y).abs() > CLICK_DISTANCE)
            {
                pressed.clicked_note_date_at = None;
            }
        }
    }

    /// The action that puts the selection head under the pointer, held within the viewport of `viewport_height`,
    /// while a press is down: from the first unit's end to the unit under the pointer when it comes before the first
    /// unit, and from the first unit's start to its end otherwise. It gives `None` when that is `selection`, and while
    /// the press is a click on a note date. When it gives an action it records that the press dragged, which its
    /// [`Self::release`] then says.
    #[must_use]
    pub fn selection_under_pointer(
        &mut self,
        selection: Option<Selection>,
        units: &impl TextUnitsAt,
        viewport_height: u32,
    ) -> Option<Action> {
        let pressed = self
            .pressed
            .as_mut()
            .filter(|pressed| pressed.clicked_note_date_at.is_none())?;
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
        let moves = selection != Some(under_pointer);
        pressed.dragged |= moves;
        moves.then_some(Action::DragSelection(under_pointer))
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

    /// A press of the secondary button, a right-click, at `point` while the selection is `selection`. On a selection
    /// that holds characters or a note date it keeps the selection; elsewhere it selects the word or the note date
    /// there, or puts a caret where neither is. It forgets the clicks counted, and gives `None` where there is no text
    /// under the pointer.
    pub fn press_secondary(
        &mut self,
        point: Point,
        selection: Option<Selection>,
        units: &impl TextUnitsAt,
    ) -> Option<RightClicked> {
        let caret = units.text_unit_at(point, SelectingBy::Character)?;
        self.click_counting.forget();
        if selection.is_some_and(|selection| lies_at(selection, caret.start, point, units)) {
            return Some(RightClicked::OnSelection);
        }
        let pressed = units.word_drawn_at(point).unwrap_or(caret);
        Some(RightClicked::Elsewhere(Selection {
            anchor: pressed.start,
            head: pressed.end,
        }))
    }

    /// Forgets the clicks counted, so that the next press is a single click.
    pub const fn forget_clicks(&mut self) {
        self.click_counting.forget();
    }

    /// The press is released, and gives [`Action::ReleasePress`] when one was down that selected something.
    pub const fn release(&mut self) -> Option<Action> {
        match self.pressed.take() {
            Some(pressed) if pressed.clicked_note_date_at.is_none() => Some(Action::ReleasePress {
                after_drag: pressed.dragged,
            }),
            _ => None,
        }
    }

    /// The first block under the note date whose start is where a drag of the press down selects from, or `None` when
    /// no press is down or it selects from a text position.
    #[must_use]
    pub fn first_block_under_the_note_date_dragged_from(&self) -> Option<BlockId> {
        match self.pressed.as_ref()?.first_unit.start {
            SelectionEnd::NoteDateStart(first_block) => Some(first_block),
            SelectionEnd::Text(_) => None,
        }
    }

    /// The press is cancelled, and gives no action.
    pub const fn cancel(&mut self) {
        self.pressed = None;
    }
}

fn lies_at(
    selection: Selection,
    position: SelectionEnd,
    point: Point,
    units: &impl TextUnitsAt,
) -> bool {
    if selection.is_caret() {
        return false;
    }
    let (start, end) = if units.comes_before(selection.head, selection.anchor) {
        (selection.head, selection.anchor)
    } else {
        (selection.anchor, selection.head)
    };
    if units.comes_before(position, start) || units.comes_before(end, position) {
        return false;
    }
    let between_its_ends = units.comes_before(start, position) && units.comes_before(position, end);
    between_its_ends
        || position.is_note_date_start()
        || units.text_is_drawn_at(point, &(start..end))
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
