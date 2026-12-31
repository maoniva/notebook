use geometry::{Point, pixels_from_whole};
use host_contract::{
    EventOutcome, Haptic, Haptics, HostRequest, HostState, HostTime, PointerKind, ScrollerMotion,
    ServiceRequest,
};
use notebook_drawing::NEW_NOTE_PULL;
use notebook_editor::{NewNotePull, PullChange};

use super::NotebookShell;
use super::new_note_control::new_note_action;
use super::toolbar::theme_for;
use notebook_toolbar::{NewNoteBar, new_note_bar_size};

#[derive(Debug, Default)]
pub struct PulledNewNoteControl {
    follows_fingers: bool,
    pull: NewNotePull,
    pub(super) look: Option<NewNoteBar>,
}

impl NotebookShell {
    pub(super) fn open_new_note_pull(&mut self, state: &HostState) {
        self.new_note_pull.follows_fingers = state.abilities.primary_pointer == PointerKind::Finger;
    }

    pub(super) fn follow_new_note_pull(
        &mut self,
        motion: ScrollerMotion,
        time: HostTime,
    ) -> EventOutcome {
        if !self.new_note_pull.follows_fingers {
            return EventOutcome::Handled;
        }
        if self.settings_pane_lies_in_the_platforms_sheet() {
            self.new_note_pull.pull = NewNotePull::default();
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

    pub(super) fn place_new_note_pull(&mut self, state: &HostState) {
        let toolbar_shown = self.toolbar_shown();
        let viewport_height = i32::try_from(self.viewport_height()).unwrap_or(i32::MAX);
        let control = &mut self.new_note_pull;
        control.look = None;
        if !control.follows_fingers {
            return;
        }
        let distance = control.pull.distance();
        let room_height = pixels_from_whole(i32::try_from(distance).unwrap_or(i32::MAX));
        let theme = theme_for(state);
        let bar_size = new_note_bar_size(&theme);
        if toolbar_shown || room_height < bar_size.height {
            return;
        }
        let room_top = pixels_from_whole(viewport_height) - room_height;
        let armed = control.pull.is_armed();
        let opacity = if armed {
            NEW_NOTE_PULL.opacity_when_armed
        } else {
            let faint = u32::from(NEW_NOTE_PULL.opacity_before_armed) * distance
                / NEW_NOTE_PULL.arming_distance.max(1);
            u8::try_from(faint).unwrap_or(NEW_NOTE_PULL.opacity_before_armed)
        };
        control.look = Some(NewNoteBar {
            theme,
            top_left: Point::new(
                ((state.area.size.width - bar_size.width) / 2.0).floor(),
                room_top + ((room_height - bar_size.height) / 2.0).floor(),
            ),
            opacity,
            on: armed && NEW_NOTE_PULL.on_when_armed,
            takes_pointer: false,
        });
    }

    pub(super) fn play_haptic(&mut self, haptic: Haptic) {
        if self.host_state_is(|host| host.abilities.haptics == Haptics::Played) {
            let id = self.service_ids.next_id();
            self.requests.push(HostRequest::Service {
                id,
                service: ServiceRequest::PlayHaptic(haptic),
            });
        }
    }
}
