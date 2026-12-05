use std::time::Duration;

use drawing::DisplayList;
use geometry::Point;
use host_contract::{FrameRequest, HostTime};
use notebook_editor::{OpenSidebars, Sidebar};
use notebook_model::{Id, NoteId, Time};
use notebook_notes_sidebar::{
    NoteDialog, NoteDialogAsks, NoteListBands, NoteListPlace, NoteListRows,
};
use notebook_store::NoteSummary;

use super::sides_of;
use crate::notebook_app::NotebookApp;
use crate::notebook_app::dialogs::OpenDialog;

const WHOLE_SLIDE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slide {
    Opening,
    Closing,
}

const fn millis(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    NoteOrderMenu,
    NoteDialog,
    NewNoteControl,
}

const SHOWN_OVER_THE_OPEN_NOTES_SIDEBAR: [Shown; 3] = [
    Shown::NoteOrderMenu,
    Shown::NoteDialog,
    Shown::NewNoteControl,
];
const NEW_NOTE_CONTROL_FADING: u8 = 128;

const VIEWS: [(Sidebar, Slide, Duration); 20] = [
    (Sidebar::Notes, Slide::Opening, millis(20)),
    (Sidebar::Notes, Slide::Opening, millis(60)),
    (Sidebar::Notes, Slide::Opening, millis(150)),
    (Sidebar::Notes, Slide::Opening, WHOLE_SLIDE),
    (Sidebar::Notes, Slide::Closing, millis(60)),
    (Sidebar::Notes, Slide::Closing, millis(200)),
    (Sidebar::Notes, Slide::Closing, millis(215)),
    (Sidebar::Notes, Slide::Closing, millis(235)),
    (Sidebar::Notes, Slide::Closing, millis(245)),
    (Sidebar::Notes, Slide::Closing, millis(350)),
    (Sidebar::Info, Slide::Opening, millis(20)),
    (Sidebar::Info, Slide::Opening, millis(60)),
    (Sidebar::Info, Slide::Opening, millis(150)),
    (Sidebar::Info, Slide::Opening, WHOLE_SLIDE),
    (Sidebar::Info, Slide::Closing, millis(60)),
    (Sidebar::Info, Slide::Closing, millis(200)),
    (Sidebar::Info, Slide::Closing, millis(215)),
    (Sidebar::Info, Slide::Closing, millis(235)),
    (Sidebar::Info, Slide::Closing, millis(245)),
    (Sidebar::Info, Slide::Closing, millis(350)),
];
const SAMPLE_PREVIEWS: [&str; 4] = [
    "Groceries for the week",
    "A walk by the river 🌿",
    "Notes from Tuesday's meeting",
    "Ideas",
];

impl NotebookApp {
    pub(in crate::notebook_app) fn warm_up_view(&mut self, number: usize) -> Option<DisplayList> {
        let (sidebar, slide, into_the_slide, shown) =
            if let Some(&(sidebar, slide, into_the_slide)) = VIEWS.get(number) {
                (sidebar, slide, into_the_slide, None)
            } else {
                let shown = *SHOWN_OVER_THE_OPEN_NOTES_SIDEBAR.get(number - VIEWS.len())?;
                (Sidebar::Notes, Slide::Opening, WHOLE_SLIDE, Some(shown))
            };
        let state = self.host_state?;
        let kept_sidebars = self.sidebars.clone();
        let kept_model = self.model.clone();
        let kept_wakes = self.wakes;
        let requests_before = self.requests.len();
        let time = self.slide_for_warm_up(sidebar, slide, into_the_slide);
        self.keep_note_list_in_place(time);
        self.give_sample_notes_while_none_are_read(time);
        self.place_info_sidebar_for_frame(state, time);
        let time = shown.map_or(time, |shown| {
            self.show_for_warm_up(shown, time);
            HostTime(time.0 + WHOLE_SLIDE)
        });
        let mut frame = self.draw(FrameRequest { time });
        if shown == Some(Shown::NewNoteControl) {
            let mut row = Self::new_note_row(state);
            row.place_at(Point::new(0.0, 0.0));
            row.draw_faded(u8::MAX, &mut frame.display_list);
            row.draw_faded(NEW_NOTE_CONTROL_FADING, &mut frame.display_list);
        }
        self.sidebars = kept_sidebars;
        self.model = kept_model;
        self.wakes = kept_wakes;
        self.requests.truncate(requests_before);
        Some(frame.display_list)
    }

    fn slide_for_warm_up(
        &mut self,
        sidebar: Sidebar,
        slide: Slide,
        into_the_slide: Duration,
    ) -> HostTime {
        let started = self.last_event_time;
        let open = self.model.open_sidebars();
        let with_sidebar = |shown: bool| match sidebar {
            Sidebar::Notes => OpenSidebars {
                notes: shown,
                ..open
            },
            Sidebar::Info => OpenSidebars {
                info: shown,
                ..open
            },
        };
        let (from, to) = match slide {
            Slide::Opening => (with_sidebar(false), with_sidebar(true)),
            Slide::Closing => (with_sidebar(true), with_sidebar(false)),
        };
        let slide_started = HostTime(started.0 + WHOLE_SLIDE);
        let drawn_at = HostTime(slide_started.0 + into_the_slide);
        self.model = self.model.clone().with_open_sidebars(to);
        if let Some(sidebars) = self.sidebars.sidebars.as_mut() {
            sidebars.set_open(sides_of(from), started);
            sidebars.advance(slide_started);
            sidebars.set_open(sides_of(to), slide_started);
            sidebars.advance(drawn_at);
        }
        drawn_at
    }

    fn show_for_warm_up(&mut self, shown: Shown, time: HostTime) {
        match shown {
            Shown::NoteOrderMenu => self.open_note_order_menu(false, time),
            Shown::NewNoteControl => {}
            Shown::NoteDialog => {
                let Some(state) = self.host_state else {
                    return;
                };
                let theme = crate::notebook_app::toolbar::theme_for(state)
                    .for_pointer(state.abilities.primary_pointer);
                let asks = NoteDialogAsks::Delete {
                    note: sample_notes(self.wall_time(time))[0].id,
                    preview: Some(SAMPLE_PREVIEWS[0].to_owned()),
                };
                self.sidebars.open_dialog =
                    Some(OpenDialog::Note(NoteDialog::show(asks, theme, time)));
                self.place_dialog();
            }
        }
    }

    fn give_sample_notes_while_none_are_read(&mut self, time: HostTime) {
        let read = self
            .library
            .notebook()
            .is_some_and(|notebook| !notebook.notes.is_empty());
        let Some(place) = self.notes_sidebar_place().filter(|_| !read) else {
            return;
        };
        let now = self.wall_time(time);
        let notes = sample_notes(now);
        let note_order = self.model.note_order();
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.place(
                NoteListPlace {
                    content: place.content,
                    shown: place.shown,
                    sync_status_band: 0.0,
                    bands: NoteListBands::Beside,
                },
                notes.len(),
            );
            note_list.give_rows(
                (NoteListRows::Notes(&notes), note_order),
                now,
                &mut self.fonts,
            );
        }
    }
}

fn sample_notes(now: Time) -> Vec<NoteSummary> {
    SAMPLE_PREVIEWS
        .iter()
        .zip(0_u8..)
        .map(|(preview, number)| NoteSummary {
            id: NoteId::new(Id::new(now, [number; 10])),
            created: now,
            modified: now,
            written: None,
            block_count: 1,
            text_bytes: preview.len() as u64,
            large_heading_count: 0,
            small_heading_count: 0,
            height: None,
            preview: Some((*preview).to_owned()),
        })
        .collect()
}
