use drawing::{Colour, DisplayList};
use host_contract::{EventOutcome, HostEvent, HostEventKind, HostRequest, HostTime};
use interface_kit::{ControlDescriptions, ControlId};
use notebook_notes_sidebar::{NoteList, NoteListPlace};

use super::NotebookApp;
use super::toolbar::theme_for;

const SHOWN_PROGRESS: f32 = 0.001;

impl NotebookApp {
    /// The note list's scrolled place, or `None` while the notes sidebar shows none of it.
    ///
    /// A host sees the note list's scroller only where it owns its scrollers, so this is how a script reads it
    /// elsewhere.
    #[must_use]
    pub fn note_list_offset(&self) -> Option<f64> {
        self.sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
            .map(NoteList::offset)
    }

    pub(super) fn make_note_list(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let mut note_list = NoteList::new(theme_for(state), state.abilities.key_conventions);
        note_list.handle_event(
            &HostEvent {
                time,
                kind: HostEventKind::StateChanged(state),
            },
            &[],
        );
        self.sidebars.note_list = Some(note_list);
        self.keep_note_list_in_place(time);
    }

    pub(super) fn keep_note_list_in_place(&mut self, time: HostTime) {
        let shows = self.notes_sidebar_shows();
        let switcher_place = self.notes_sidebar_place().filter(|_| shows);
        self.place_notebook_switcher(switcher_place, time);
        let Some(place) = self
            .sidebars
            .sidebars
            .as_ref()
            .map(|sidebars| sidebars.places().left)
        else {
            return;
        };
        let now = self.launch_time.after(self.last_event_time.0);
        let note_read = self.note_read();
        let notes = self
            .library
            .notebook()
            .map_or(&[][..], |notebook| notebook.notes.as_slice());
        let Some(note_list) = self.sidebars.note_list.as_mut() else {
            return;
        };
        if !shows {
            note_list.hide();
            return;
        }
        note_list.place(
            NoteListPlace {
                content: place.content,
                shown: place.shown,
            },
            notes.len(),
        );
        if note_list.follow_note_read(note_read, time) {
            self.requests.push(HostRequest::Frame);
        }
        note_list.give_rows(notes, now, &mut self.fonts);
    }

    pub(super) fn note_list_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let notes = self
            .library
            .notebook()
            .map_or(&[][..], |notebook| notebook.notes.as_slice());
        let response = self.sidebars.note_list.as_mut()?.handle_event(event, notes);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        let acted = response.action.is_some();
        if let Some(action) = response.action {
            self.end_composition_for_own_change();
            self.apply_action(action, event.time);
        }
        if response.redraw || acted {
            self.keep_note_list_in_place(event.time);
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn advance_note_list(&mut self, time: HostTime) {
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.advance(time);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            switcher.advance(time);
        }
        self.keep_note_list_in_place(time);
    }

    pub(super) fn note_list_wake_at(&self) -> Option<HostTime> {
        self.sidebars.note_list.as_ref().and_then(NoteList::wake_at)
    }

    pub(super) fn drain_note_list_requests(&mut self) {
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.drain_requests(&mut self.requests);
        }
    }

    pub(super) fn draw_note_list(&self, paper: Colour, display_list: &mut DisplayList) {
        if let Some(note_list) = self
            .sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
        {
            note_list.draw(paper, display_list);
        }
    }

    pub(super) fn describe_note_list(
        &self,
        sidebar: ControlId,
        descriptions: &mut ControlDescriptions,
    ) {
        if let Some(note_list) = self
            .sidebars
            .note_list
            .as_ref()
            .filter(|_| self.notes_sidebar_shows())
        {
            note_list.describe(sidebar, descriptions);
        }
    }

    fn notes_sidebar_shows(&self) -> bool {
        self.notes_sidebar_place()
            .is_some_and(|place| place.progress > SHOWN_PROGRESS)
    }

    fn note_read(&self) -> Option<usize> {
        let anchor = self.view.as_ref()?.viewport_anchor()?;
        let note = self.library.loaded_note_block(anchor.block)?.note;
        self.library
            .notebook()?
            .notes
            .iter()
            .position(|summary| summary.id == note)
    }
}
