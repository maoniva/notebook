use drawing::DisplayList;
use geometry::{Point, Rect, Size, pixels_from_whole};
use host_contract::{
    EventOutcome, HostRequest, HostState, HostTime, PointerEvent, PointerKind, PointerPhase,
};
use interface_kit::{Button, ControlDescriptions, ControlId, Fade, Row};
use notebook_drawing::NEW_NOTE_CONTROL_HEIGHT;
use notebook_editor::{NamedAction, action_named};
use notebook_view::NotebookView;

use super::NotebookShell;
use super::toolbar::theme_for;
use crate::caret_placing::NotesShift;

const NEW_NOTE_ACTION_NAME: &str = "new note";

pub(super) const NEW_NOTE_CONTROL: ControlId = ControlId::new("new note", 0);

#[derive(Debug, Default)]
pub struct NewNoteControl {
    shown: Option<ShownControl>,
}

#[derive(Debug)]
struct ShownControl {
    row: Row,
    action: NamedAction,
    fade: Fade,
    mouse_at: Option<Point>,
    drawn: Option<Rect>,
}

impl NotebookShell {
    /// The height of the notebook view, or `None` until it is open: every note view and note separator, and the
    /// room kept below the last note for an on-screen keyboard. The new note control adds nothing to it.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees what room is
    /// kept.
    #[must_use]
    pub fn notebook_height(&self) -> Option<u64> {
        self.view.as_ref().map(NotebookView::notebook_height)
    }

    pub(super) fn open_new_note_control(&mut self, state: HostState) {
        if state.abilities.primary_pointer == PointerKind::Finger {
            return;
        }
        self.new_note_control.shown = Some(ShownControl {
            row: Self::new_note_row(state),
            action: new_note_action(),
            fade: Fade::default(),
            mouse_at: None,
            drawn: None,
        });
    }

    pub(super) fn new_note_row(state: HostState) -> Row {
        let mut row = Row::new(vec![Button::plus("New Note")], theme_for(state));
        row.set_device_scale(state.area.scale);
        row
    }

    pub(super) fn new_note_control_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind == PointerKind::Mouse {
            let mouse_at = (pointer.phase != PointerPhase::Leave).then_some(pointer.position);
            self.new_note_control.shown.as_mut()?.mouse_at = mouse_at;
        }
        let faded = self.fade_new_note_control(time, self.last_frame.shift);
        let control = self.new_note_control.shown.as_mut()?;
        if pointer.phase == PointerPhase::Down && control.drawn.is_none() {
            return None;
        }
        let response = control.row.handle_pointer(pointer);
        let action = control.action;
        if faded || response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if response.activated.is_some() {
            return Some(self.run_action(action, time));
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn new_note_control_contains(&self, point: Point) -> bool {
        self.new_note_control
            .shown
            .as_ref()
            .and_then(|control| control.drawn)
            .is_some_and(|rect| rect.contains(point))
    }

    pub(super) fn advance_new_note_control(
        &mut self,
        state: HostState,
        time: HostTime,
        shift: NotesShift,
    ) {
        self.fade_new_note_control(time, shift);
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return;
        };
        let theme = theme_for(state);
        control.row.set_theme(theme);
        control.row.set_device_scale(state.area.scale);
        let opacity = control.fade.opacity(time, theme.control_fade);
        control.drawn = (opacity > 0).then(|| control.row.control_rect(0)).flatten();
        if !control.fade.is_still(time, theme.control_fade) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn draw_new_note_control(
        &self,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let Some(control) = self.new_note_control.shown.as_ref() else {
            return;
        };
        let opacity = control.fade.opacity(time, theme_for(state).control_fade);
        if opacity > 0 {
            control.row.draw_faded(opacity, display_list);
        }
    }

    /// Where the last frame drew the new note control, or the pull's, or `None` when it drew neither.
    #[must_use]
    pub fn drawn_new_note_control(&self) -> Option<Rect> {
        self.new_note_control
            .shown
            .as_ref()
            .and_then(|control| control.drawn)
            .or_else(|| self.drawn_new_note_pull())
    }

    /// The new note control, while it is drawn.
    #[must_use]
    pub fn new_note_control_described(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        let drawn =
            (self.new_note_control.shown.as_ref()).filter(|control| control.drawn.is_some());
        if let Some(description) =
            drawn.and_then(|control| control.row.control_description(0, NEW_NOTE_CONTROL, None))
        {
            descriptions.push(description);
        }
        descriptions
    }

    fn fade_new_note_control(&mut self, time: HostTime, shift: NotesShift) -> bool {
        let place = self
            .control_place_on_screen(shift)
            .filter(|_| !self.toolbar_shown() && !self.dialog_shows());
        let Some(state) = self.host_state else {
            return false;
        };
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return false;
        };
        let Some(place) = place else {
            return control
                .fade
                .show(false, time, theme_for(state).control_fade);
        };
        let row_size = control.row.size();
        control.row.place_at(Point::new(
            ((place.size.width - row_size.width) / 2.0).floor(),
            place.origin.y + ((place.size.height - row_size.height) / 2.0).floor(),
        ));
        let over_place = control.mouse_at.is_some_and(|point| place.contains(point));
        control
            .fade
            .show(over_place, time, theme_for(state).control_fade)
    }

    fn control_place_on_screen(&self, shift: NotesShift) -> Option<Rect> {
        let view = self.view.as_ref()?;
        let state = self.host_state?;
        let place_top = view
            .last_note_view_bottom()
            .checked_sub(u64::from(NEW_NOTE_CONTROL_HEIGHT))?;
        let screen_top = view.distance_below_viewport_top(place_top) - i64::from(shift.bounce);
        let height = i32::try_from(NEW_NOTE_CONTROL_HEIGHT).ok()?;
        let viewport_height = i64::from(view.viewport_height());
        if screen_top >= viewport_height || screen_top + i64::from(height) <= 0 {
            return None;
        }
        Some(Rect::new(
            Point::new(
                0.0,
                shift.on_screen(view.distance_below_viewport_top(place_top)),
            ),
            Size::new(state.area.size.width, pixels_from_whole(height)),
        ))
    }
}

pub(super) fn new_note_action() -> NamedAction {
    action_named(NEW_NOTE_ACTION_NAME)
        .expect("the action table names the new note action")
        .action
}
