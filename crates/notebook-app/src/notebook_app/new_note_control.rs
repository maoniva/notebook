use drawing::DisplayList;
use geometry::{Point, Rect, Size, pixels_from_whole};
use host_contract::{
    EventOutcome, HostRequest, HostState, HostTime, PointerEvent, PointerKind, PointerPhase,
};
use interface_kit::{Button, Fade, Row};
use notebook_drawing::NEW_NOTE_CONTROL_ROOM;
use notebook_editor::{Action, action_named};
use notebook_view::NotebookView;
use text_layout::TextStyle;

use super::NotebookApp;
use super::toolbar::theme_for;
use crate::environment::picture;

const NEW_NOTE_ACTION_NAME: &str = "new note";

#[derive(Debug, Default)]
pub struct NewNoteControl {
    shown: Option<ShownControl>,
}

#[derive(Debug)]
struct ShownControl {
    row: Row,
    action: Action,
    fade: Fade,
    mouse_at: Option<Point>,
    drawn: Option<Rect>,
}

impl NotebookApp {
    /// The height of the notebook view, or `None` until it is open: every note view and note separator, and the
    /// room kept below the last note for the new note control.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees whether room is
    /// kept for the control.
    #[must_use]
    pub fn notebook_height(&self) -> Option<u64> {
        self.view.as_ref().map(NotebookView::notebook_height)
    }

    pub(super) fn open_new_note_control(&mut self, state: HostState) {
        if state.abilities.primary_pointer == PointerKind::Finger {
            return;
        }
        self.new_note_control.shown = Some(ShownControl {
            row: self.new_note_row(state),
            action: new_note_action(),
            fade: Fade::default(),
            mouse_at: None,
            drawn: None,
        });
    }

    pub(super) fn new_note_row(&mut self, state: HostState) -> Row {
        let theme = theme_for(state);
        let button = Button::labelled(&mut self.fonts, "+", TextStyle::default(), &theme);
        Row::new(vec![button], theme)
    }

    pub(super) fn room_below_last_note(&self) -> u32 {
        let control_room = if self.new_note_control.shown.is_some() {
            NEW_NOTE_CONTROL_ROOM
        } else {
            0
        };
        control_room.max(self.keyboard_room)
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
        let faded = self.fade_new_note_control(time);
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
            .is_some_and(|rect| {
                (rect.origin.x..rect.origin.x + rect.size.width).contains(&point.x)
                    && (rect.origin.y..rect.origin.y + rect.size.height).contains(&point.y)
            })
    }

    pub(super) fn draw_new_note_control(
        &mut self,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        self.fade_new_note_control(time);
        let backdrop = picture(state).theme.paper;
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return;
        };
        let theme = theme_for(state);
        control.row.set_theme(theme);
        let opacity = control.fade.opacity(time, &theme);
        control.drawn = (opacity > 0).then(|| control.row.control_rect(0)).flatten();
        if opacity > 0 {
            control.row.draw_faded(backdrop, opacity, display_list);
        }
        if !control.fade.is_still(time, &theme) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn drawn_new_note_control(&self) -> Option<(&'static str, Rect)> {
        let rect = self
            .new_note_control
            .shown
            .as_ref()
            .and_then(|control| control.drawn)
            .or_else(|| self.drawn_new_note_pull())?;
        Some((NEW_NOTE_ACTION_NAME, rect))
    }

    fn fade_new_note_control(&mut self, time: HostTime) -> bool {
        let room = self.room_on_screen().filter(|_| !self.toolbar_shown());
        let Some(state) = self.host_state else {
            return false;
        };
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return false;
        };
        let Some(room) = room else {
            return control.fade.show(false, time, &theme_for(state));
        };
        let row_size = control.row.size();
        control.row.place_at(Point::new(
            ((room.size.width - row_size.width) / 2.0).floor(),
            room.origin.y + ((room.size.height - row_size.height) / 2.0).floor(),
        ));
        let over_place = control.mouse_at.is_some_and(|point| {
            (room.origin.y..room.origin.y + room.size.height).contains(&point.y)
                && (0.0..room.size.width).contains(&point.x)
        });
        control.fade.show(over_place, time, &theme_for(state))
    }

    fn room_on_screen(&self) -> Option<Rect> {
        let view = self.view.as_ref()?;
        let state = self.host_state?;
        let room = view.room_below_last_note();
        let room_top = view.notebook_height().checked_sub(u64::from(room))?;
        let screen_top = i64::try_from(room_top).ok()?
            - i64::try_from(view.viewport_offset()).ok()?
            - i64::from(self.drawn_bounce);
        let height = i32::try_from(room).ok()?;
        let viewport_height = i64::from(view.viewport_height());
        if room == 0 || screen_top >= viewport_height || screen_top + i64::from(height) <= 0 {
            return None;
        }
        Some(Rect::new(
            Point::new(0.0, pixels_from_whole(i32::try_from(screen_top).ok()?)),
            Size::new(state.area.size.width, pixels_from_whole(height)),
        ))
    }
}

pub(super) fn new_note_action() -> Action {
    action_named(NEW_NOTE_ACTION_NAME)
        .expect("the action table names the new note action")
        .action
}
