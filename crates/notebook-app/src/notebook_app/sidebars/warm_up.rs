use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    FrameRequest, HostState, HostTime, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};
use interface_kit::{BarLook, Row};
use notebook_editor::{OpenSidebars, Sidebar};
use notebook_model::{Formats, Id, NoteId, Time};
use notebook_notes_sidebar::{NoteDialog, NoteDialogAsks};
use notebook_store::NoteSummary;
use notebook_toolbar::{SelectionHolds, Toolbar, ToolbarState};

use super::sides_of;
use crate::notebook_app::NotebookApp;
use crate::notebook_app::dialogs::OpenDialog;
use crate::notebook_app::toolbar::{theme_for, toolbar_width};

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
    NewNoteControlFading,
    NewNoteControlHovered,
    NewNoteControlHeld,
    ToolbarOn,
    ToolbarOnInHalfItsRoom,
    ToolbarControlHovered,
    ToolbarControlHeld,
}

impl Shown {
    const fn is_hovered(self) -> bool {
        matches!(
            self,
            Self::NewNoteControlHovered | Self::ToolbarControlHovered
        )
    }
}

const SHOWN_OVER_THE_OPEN_NOTES_SIDEBAR: [Shown; 10] = [
    Shown::NoteOrderMenu,
    Shown::NoteDialog,
    Shown::NewNoteControl,
    Shown::NewNoteControlFading,
    Shown::NewNoteControlHovered,
    Shown::NewNoteControlHeld,
    Shown::ToolbarOn,
    Shown::ToolbarOnInHalfItsRoom,
    Shown::ToolbarControlHovered,
    Shown::ToolbarControlHeld,
];

fn shown_over_the_open_notes_sidebar(primary_pointer: PointerKind) -> impl Iterator<Item = Shown> {
    SHOWN_OVER_THE_OPEN_NOTES_SIDEBAR
        .into_iter()
        .filter(move |shown| primary_pointer == PointerKind::Mouse || !shown.is_hovered())
}

const NEW_NOTE_CONTROL_FADING: u8 = 128;
const WHOLE_TOOLBAR: BarLook = BarLook {
    opacity: u8::MAX,
    scale: 1.0,
};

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
        let state = self.host_state?;
        let (sidebar, slide, into_the_slide, shown) =
            if let Some(&(sidebar, slide, into_the_slide)) = VIEWS.get(number) {
                (sidebar, slide, into_the_slide, None)
            } else {
                let shown = shown_over_the_open_notes_sidebar(state.abilities.primary_pointer)
                    .nth(number - VIEWS.len())?;
                (Sidebar::Notes, Slide::Opening, WHOLE_SLIDE, Some(shown))
            };
        let kept_sidebars = self.sidebars.clone();
        let kept_model = self.model.clone();
        let kept_wakes = self.wakes;
        let requests_before = self.requests.len();
        let time = self.slide_for_warm_up(sidebar, slide, into_the_slide);
        let read = self
            .library
            .notebook()
            .is_some_and(|notebook| !notebook.notes.is_empty());
        let sample_notes = (!read).then(|| sample_notes(self.wall_time(self.last_event_time)));
        self.keep_note_list_in_place_showing(time, sample_notes.as_deref());
        self.place_info_sidebar_for_frame(state, time);
        let time = shown.map_or(time, |shown| {
            self.show_for_warm_up(shown, time);
            HostTime(time.0 + WHOLE_SLIDE)
        });
        let mut frame = self.draw(FrameRequest { time });
        if let Some(shown) = shown {
            self.draw_control_for_warm_up(shown, state, time, &mut frame.display_list);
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
            Shown::NewNoteControl
            | Shown::NewNoteControlFading
            | Shown::NewNoteControlHovered
            | Shown::NewNoteControlHeld
            | Shown::ToolbarOn
            | Shown::ToolbarOnInHalfItsRoom
            | Shown::ToolbarControlHovered
            | Shown::ToolbarControlHeld => {}
            Shown::NoteDialog => {
                let Some(state) = self.host_state else {
                    return;
                };
                let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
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
}

impl NotebookApp {
    fn draw_control_for_warm_up(
        &mut self,
        shown: Shown,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let pointer = state.abilities.primary_pointer;
        match shown {
            Shown::NoteOrderMenu | Shown::NoteDialog => {}
            Shown::NewNoteControl => new_note_row_at_origin(state).draw(display_list),
            Shown::NewNoteControlFading => {
                new_note_row_at_origin(state).draw_faded(NEW_NOTE_CONTROL_FADING, display_list);
            }
            Shown::NewNoteControlHovered | Shown::NewNoteControlHeld => {
                let mut row = new_note_row_at_origin(state);
                if let Some(control) = row.control_rect(0) {
                    let (kind, phase) = pointing_for(shown, pointer);
                    row.handle_pointer(&pointed_at_middle_of(control, kind, phase));
                }
                row.draw(display_list);
            }
            Shown::ToolbarOn | Shown::ToolbarOnInHalfItsRoom => {
                let mut toolbar = self.toolbar_on_for_warm_up(state);
                let width = toolbar_width(state);
                let room_width = if shown == Shown::ToolbarOn {
                    width
                } else {
                    width / 2.0
                };
                place_toolbar_at_origin(&mut toolbar, state, room_width);
                toolbar.draw(WHOLE_TOOLBAR, Point::new(0.0, 0.0), display_list);
            }
            Shown::ToolbarControlHovered | Shown::ToolbarControlHeld => {
                let mut toolbar = self.toolbar_on_for_warm_up(state);
                place_toolbar_at_origin(&mut toolbar, state, toolbar_width(state));
                if let Some((_, control)) = toolbar.control_rects().into_iter().next() {
                    let (kind, phase) = pointing_for(shown, pointer);
                    toolbar.handle_pointer(&pointed_at_middle_of(control, kind, phase), time);
                }
                toolbar.draw(WHOLE_TOOLBAR, Point::new(0.0, 0.0), display_list);
            }
        }
    }

    fn toolbar_on_for_warm_up(&mut self, state: HostState) -> Toolbar {
        let mut toolbar = Toolbar::new(&mut self.fonts, theme_for(state), state.abilities);
        toolbar.show_state(
            &mut self.fonts,
            ToolbarState {
                formats: Formats::BOLD,
                can_undo: true,
                selection: SelectionHolds::Characters,
                ..ToolbarState::default()
            },
        );
        toolbar
    }
}

fn new_note_row_at_origin(state: HostState) -> Row {
    let mut row = NotebookApp::new_note_row(state);
    row.place_at(Point::new(0.0, 0.0));
    row
}

fn place_toolbar_at_origin(toolbar: &mut Toolbar, state: HostState, room_width: f32) {
    toolbar.arrange_within(room_width);
    toolbar.place_at(
        Point::new(0.0, 0.0),
        Rect::new(Point::new(0.0, 0.0), state.area.size),
    );
}

const fn pointing_for(shown: Shown, primary_pointer: PointerKind) -> (PointerKind, PointerPhase) {
    if shown.is_hovered() {
        (PointerKind::Mouse, PointerPhase::Move)
    } else {
        (primary_pointer, PointerPhase::Down)
    }
}

fn pointed_at_middle_of(control: Rect, kind: PointerKind, phase: PointerPhase) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind,
        phase,
        position: Point::new(
            control.origin.x + control.size.width / 2.0,
            control.origin.y + control.size.height / 2.0,
        ),
        button: (phase == PointerPhase::Down).then_some(PointerButton::Primary),
        modifiers: Modifiers::default(),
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
