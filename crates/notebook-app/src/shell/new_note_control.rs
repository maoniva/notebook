use geometry::{Point, Rect, Size, pixels_from_whole};
use host_contract::{HostRequest, HostState, HostTime, PointerEvent, PointerKind, PointerPhase};
use interface_kit::Fade;
use notebook_drawing::{NEW_NOTE_CONTROL_HEIGHT, NotesShift};
use notebook_editor::{NamedAction, action_named};
use notebook_view::NotebookView;

use super::NotebookShell;
use super::revealing::sheet_height;
use super::toolbar::theme_for;
use notebook_toolbar::{NewNoteBar, new_note_bar_size};

const NEW_NOTE_ACTION_NAME: &str = "new note";

#[derive(Debug, Default)]
pub struct NewNoteControl {
    shown: Option<ShownControl>,
}

#[derive(Debug)]
struct ShownControl {
    fade: Fade,
    mouse_at: Option<Point>,
    look: NewNoteBar,
}

impl NotebookShell {
    /// The height of the notebook view, or `None` until it is open: every note view and note separator, and the
    /// room kept below the last note for an on-screen keyboard, for a platform sheet over the notebook, for the
    /// last note info header on the strip or for the new note control, which adds nothing to it where the last note's
    /// bottom margin holds the control.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees what room is
    /// kept.
    #[must_use]
    pub fn notebook_height(&self) -> Option<u64> {
        self.view.as_ref().map(NotebookView::notebook_height)
    }

    pub(super) fn room_below_last_note(&self) -> u32 {
        let control_room = if self.new_note_control.shown.is_some() {
            NEW_NOTE_CONTROL_HEIGHT
        } else {
            0
        };
        let sheet_room = self
            .host_state
            .as_ref()
            .map_or(0, |state| sheet_height(state));
        self.keyboard_room
            .max(control_room)
            .max(sheet_room)
            .max(self.sidebars.room_for_last_note_info_header)
    }

    pub(super) fn open_new_note_control(&mut self, state: &HostState) {
        if state.abilities.primary_pointer == PointerKind::Finger {
            return;
        }
        self.new_note_control.shown = Some(ShownControl {
            fade: Fade::default(),
            mouse_at: None,
            look: NewNoteBar {
                theme: theme_for(state),
                takes_pointer: true,
                ..NewNoteBar::HIDDEN
            },
        });
    }

    pub(crate) fn press_new_note_control(&mut self) {
        let _ = self.run_action(new_note_action(), self.last_event_time);
    }

    pub(super) fn follow_mouse_over_new_note_control_place(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) {
        if pointer.kind != PointerKind::Mouse {
            return;
        }
        let in_window = !matches!(pointer.phase, PointerPhase::Leave | PointerPhase::Cancel);
        let mouse_at = (in_window && !self.strip_side_panes_hold(pointer.position))
            .then_some(pointer.position);
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return;
        };
        control.mouse_at = mouse_at;
        if self.fade_new_note_control(time, self.last_frame.shift) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn new_note_control_contains(&self, point: Point) -> bool {
        self.new_note_bar()
            .is_some_and(|bar| bar.takes_pointer && bar.rect().contains(point))
    }

    pub(super) fn advance_new_note_control(
        &mut self,
        state: &HostState,
        time: HostTime,
        shift: NotesShift,
    ) {
        self.fade_new_note_control(time, shift);
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return;
        };
        let theme = theme_for(state);
        control.look.theme = theme;
        control.look.opacity = control.fade.opacity(time, theme.control_fade);
        if !control.fade.is_still(time, theme.control_fade) {
            self.requests.push(HostRequest::Frame);
        }
    }

    /// How the new note control's bar looks while it shows, the notebook view's or the pull's, since an app has one or
    /// the other.
    #[must_use]
    pub fn new_note_bar(&self) -> Option<&NewNoteBar> {
        (self.new_note_control.shown.as_ref())
            .map(|control| &control.look)
            .or(self.new_note_pull.look.as_ref())
            .filter(|bar| bar.is_drawn())
    }

    /// Where the new note control's button is placed while its bar shows, or the pull's, or `None` when neither shows.
    #[must_use]
    pub fn drawn_new_note_control(&self) -> Option<Rect> {
        self.new_note_bar().map(NewNoteBar::button_rect)
    }

    fn fade_new_note_control(&mut self, time: HostTime, shift: NotesShift) -> bool {
        let covered = self.dialog_or_settings_pane_shows();
        let place = self
            .control_place_on_screen(shift)
            .filter(|_| !self.toolbar_shown() && !covered);
        let Some(state) = &self.host_state else {
            return false;
        };
        let Some(control) = self.new_note_control.shown.as_mut() else {
            return false;
        };
        if covered {
            control.mouse_at = None;
        }
        let Some(place) = place else {
            return control
                .fade
                .show(false, time, theme_for(state).control_fade);
        };
        let bar_size = new_note_bar_size(&theme_for(state));
        control.look.top_left = Point::new(
            ((place.size.width - bar_size.width) / 2.0).floor(),
            place.origin.y + ((place.size.height - bar_size.height) / 2.0).floor(),
        );
        let over_place = control.mouse_at.is_some_and(|point| place.contains(point));
        control
            .fade
            .show(over_place, time, theme_for(state).control_fade)
    }

    fn control_place_on_screen(&self, shift: NotesShift) -> Option<Rect> {
        let view = self.view.as_ref()?;
        let state = self.host_state.as_ref()?;
        let place_top = view.top_of_place_below_last_note(NEW_NOTE_CONTROL_HEIGHT)?;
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
