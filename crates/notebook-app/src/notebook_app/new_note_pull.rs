use drawing::DisplayList;
use geometry::{Point, Rect, pixels_from_whole};
use host_contract::{
    EventOutcome, Haptic, Haptics, HostRequest, HostState, HostTime, PointerKind, ScrollerMotion,
    ServiceRequest,
};
use interface_kit::Row;
use notebook_drawing::NEW_NOTE_PULL;
use notebook_editor::{NewNotePull, PullChange};

use super::NotebookApp;
use super::new_note_control::new_note_action;
use super::toolbar::theme_for;

#[derive(Debug, Default)]
pub struct PulledNewNoteControl {
    row: Option<Row>,
    pull: NewNotePull,
    drawn: Option<Rect>,
    opacity: u8,
}

impl NotebookApp {
    pub(super) fn open_new_note_pull(&mut self, state: HostState) {
        if state.abilities.primary_pointer == PointerKind::Finger {
            self.new_note_pull.row = Some(self.new_note_row(state));
        }
    }

    pub(super) fn follow_new_note_pull(
        &mut self,
        motion: ScrollerMotion,
        time: HostTime,
    ) -> EventOutcome {
        if self.new_note_pull.row.is_none() {
            return EventOutcome::Handled;
        }
        let distance = self.distance_past_end();
        let before = self.new_note_pull.pull;
        let change =
            self.new_note_pull
                .pull
                .follow(distance, motion, NEW_NOTE_PULL.arming_distance);
        if self.new_note_pull.pull != before {
            self.requests.push(HostRequest::Frame);
        }
        match change {
            Some(PullChange::Armed) => self.play_haptic(Haptic::Armed),
            Some(PullChange::Disarmed) => self.play_haptic(Haptic::Disarmed),
            Some(PullChange::LetGoArmed) => return self.run_action(new_note_action(), time),
            None => {}
        }
        EventOutcome::Handled
    }

    pub(super) fn place_new_note_pull(&mut self, state: HostState) {
        let toolbar_shown = self.toolbar_shown();
        let viewport_height = i32::try_from(self.viewport_height()).unwrap_or(i32::MAX);
        let control = &mut self.new_note_pull;
        control.drawn = None;
        let Some(row) = control.row.as_mut() else {
            return;
        };
        let distance = control.pull.distance();
        let room_height = pixels_from_whole(i32::try_from(distance).unwrap_or(i32::MAX));
        row.set_theme(theme_for(state));
        let row_size = row.size();
        if toolbar_shown || room_height < row_size.height {
            return;
        }
        let room_top = pixels_from_whole(viewport_height) - room_height;
        row.place_at(Point::new(
            ((state.area.size.width - row_size.width) / 2.0).floor(),
            room_top + ((room_height - row_size.height) / 2.0).floor(),
        ));
        let armed = control.pull.is_armed();
        row.set_on(0, armed && NEW_NOTE_PULL.on_when_armed);
        let opacity = if armed {
            NEW_NOTE_PULL.opacity_when_armed
        } else {
            let faint = u32::from(NEW_NOTE_PULL.opacity_before_armed) * distance
                / NEW_NOTE_PULL.arming_distance.max(1);
            u8::try_from(faint).unwrap_or(NEW_NOTE_PULL.opacity_before_armed)
        };
        control.opacity = opacity;
        control.drawn = row.control_rect(0);
    }

    pub(super) fn draw_new_note_pull(&self, display_list: &mut DisplayList) {
        let control = &self.new_note_pull;
        if let (Some(row), Some(_)) = (control.row.as_ref(), control.drawn) {
            row.draw_faded(control.opacity, display_list);
        }
    }

    pub(super) const fn drawn_new_note_pull(&self) -> Option<Rect> {
        self.new_note_pull.drawn
    }

    fn distance_past_end(&self) -> u32 {
        self.view
            .as_ref()
            .zip(self.scroller)
            .map_or(0, |(view, scroller)| {
                u32::try_from(scroller.bounce(view)).unwrap_or(0)
            })
    }

    fn play_haptic(&mut self, haptic: Haptic) {
        if self
            .host_state
            .is_some_and(|state| state.abilities.haptics == Haptics::Played)
        {
            let id = self.service_ids.next_id();
            self.requests.push(HostRequest::Service {
                id,
                service: ServiceRequest::PlayHaptic(haptic),
            });
        }
    }
}
