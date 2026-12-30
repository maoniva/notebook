use std::time::Duration;

use drawing::DisplayList;
use host_contract::{HostState, HostTime, PointerKind};
use interface_kit::StillViews;
use notebook_drawing::NEW_NOTE_PULL;
use notebook_editor::{InterfaceModel, OpenSidebars, Sidebar};
use notebook_model::{Id, NoteId, Time};
use notebook_store::NoteSummary;

mod dialogs;
mod notes_sidebar_controls;
mod toolbar_row_and_written_day;

use super::{ShownSidebars, sides_of};
use crate::shell::NotebookShell;
use crate::shell::drawing::{LastFrame, NotebookViewDrawing};
use crate::shell::kept_frame::KeptFrame;
use crate::shell::toolbar::theme_for;
use crate::wakes::Wakes;
use notebook_toolbar::{NEW_NOTE_BAR_BUTTON, NewNoteBar, NewNoteBarValues};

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
enum Opened {
    NoteListFilterMenu,
    NoteDialog,
    WrittenDayCalendar,
}

const OPENED_OVER_THE_OPEN_NOTES_SIDEBAR: [Opened; 2] =
    [Opened::NoteListFilterMenu, Opened::NoteDialog];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Held,
    Unpressed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlLook {
    NewNoteControl {
        opacity: u8,
        switched: Switched,
        pressed: Pressed,
    },
    Toolbar {
        width: ToolbarWidth,
        pressed: Pressed,
    },
    ToolbarRowScrolledByAControlAndByPartOfOne,
    SearchButtonHalfGrownIntoTheField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShownWith {
    AnyPointer,
    APointerNotAFinger,
    AFinger,
}

impl ShownWith {
    fn holds_for(self, primary_pointer: PointerKind) -> bool {
        match self {
            Self::AnyPointer => true,
            Self::APointerNotAFinger => primary_pointer != PointerKind::Finger,
            Self::AFinger => primary_pointer == PointerKind::Finger,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switched {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarWidth {
    Whole,
    Half,
}

const NEW_NOTE_CONTROL_FADING: u8 = 128;

const NEW_NOTE_BAR_PULLED_ARMED: ControlLook = ControlLook::NewNoteControl {
    opacity: NEW_NOTE_PULL.opacity_when_armed,
    switched: if NEW_NOTE_PULL.on_when_armed {
        Switched::On
    } else {
        Switched::Off
    },
    pressed: Pressed::Unpressed,
};

const fn new_note_control(opacity: u8, switched: Switched, pressed: Pressed) -> ControlLook {
    ControlLook::NewNoteControl {
        opacity,
        switched,
        pressed,
    }
}

const fn toolbar(width: ToolbarWidth, pressed: Pressed) -> ControlLook {
    ControlLook::Toolbar { width, pressed }
}

const CONTROL_LOOKS: [(ControlLook, ShownWith); 9] = [
    (
        new_note_control(u8::MAX, Switched::Off, Pressed::Unpressed),
        ShownWith::APointerNotAFinger,
    ),
    (
        new_note_control(NEW_NOTE_CONTROL_FADING, Switched::Off, Pressed::Unpressed),
        ShownWith::AnyPointer,
    ),
    (
        new_note_control(u8::MAX, Switched::Off, Pressed::Held),
        ShownWith::APointerNotAFinger,
    ),
    (NEW_NOTE_BAR_PULLED_ARMED, ShownWith::AFinger),
    (
        toolbar(ToolbarWidth::Whole, Pressed::Unpressed),
        ShownWith::AnyPointer,
    ),
    (
        toolbar(ToolbarWidth::Half, Pressed::Unpressed),
        ShownWith::APointerNotAFinger,
    ),
    (
        toolbar(ToolbarWidth::Whole, Pressed::Held),
        ShownWith::AnyPointer,
    ),
    (
        ControlLook::ToolbarRowScrolledByAControlAndByPartOfOne,
        ShownWith::AnyPointer,
    ),
    (
        ControlLook::SearchButtonHalfGrownIntoTheField,
        ShownWith::AnyPointer,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Opened(Opened),
    ControlLook(ControlLook),
}

impl Shown {
    const fn sidebar(self) -> Sidebar {
        match self {
            Self::Opened(Opened::WrittenDayCalendar) => Sidebar::Info,
            Self::Opened(Opened::NoteListFilterMenu | Opened::NoteDialog)
            | Self::ControlLook(_) => Sidebar::Notes,
        }
    }
}

fn shown_over_an_open_sidebar(primary_pointer: PointerKind) -> impl Iterator<Item = Shown> {
    let opened = OPENED_OVER_THE_OPEN_NOTES_SIDEBAR
        .into_iter()
        .map(Shown::Opened);
    let looks = CONTROL_LOOKS
        .into_iter()
        .filter(move |(_, shown_with)| shown_with.holds_for(primary_pointer))
        .map(|(look, _)| Shown::ControlLook(look));
    let opened_last = ShownWith::APointerNotAFinger
        .holds_for(primary_pointer)
        .then_some(Shown::Opened(Opened::WrittenDayCalendar));
    opened.chain(looks).chain(opened_last)
}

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

/// A view of the app the host warms its renderer up with, set up by [`NotebookShell::set_up_warm_up_view`]: the time
/// to draw it at, and what the shell puts back once it is drawn.
#[derive(Debug)]
pub struct WarmUpView {
    /// The time its frame is drawn at, after its sidebar has slid for as long as the view asks.
    pub time: HostTime,
    shown: Option<Shown>,
    kept: KeptForWarmUp,
}

#[derive(Debug)]
struct KeptForWarmUp {
    sidebars: ShownSidebars,
    side_panels: Option<interface_kit::SidePanelsMoment>,
    model: InterfaceModel,
    wakes: Wakes,
    requests_before: usize,
    frame_time: HostTime,
    last_frame: LastFrame,
    kept_frame: KeptFrame,
    notebook_view_drawing: NotebookViewDrawing,
}

impl NotebookShell {
    /// Sets the shell up as the warm-up view `number` shows it, or gives `None` once every view has been shown or
    /// before the host has started the app.
    ///
    /// The kit's app draws the frame at the view's time, and [`Self::finish_warm_up_view`] then puts the shell back.
    pub fn set_up_warm_up_view(&mut self, number: usize) -> Option<WarmUpView> {
        let state = &self.host_state.clone()?;
        let (sidebar, slide, into_the_slide, shown) =
            if let Some(&(sidebar, slide, into_the_slide)) = VIEWS.get(number) {
                (sidebar, slide, into_the_slide, None)
            } else {
                let shown = shown_over_an_open_sidebar(state.abilities.primary_pointer)
                    .nth(number - VIEWS.len())?;
                (shown.sidebar(), Slide::Opening, WHOLE_SLIDE, Some(shown))
            };
        let kept = KeptForWarmUp {
            sidebars: self.sidebars.clone(),
            side_panels: self
                .sidebars
                .started_side_panels()
                .map(interface_kit::SidePanelsPlace::moment),
            model: self.model.clone(),
            wakes: self.wakes,
            requests_before: self.requests.len(),
            frame_time: self.frame_time,
            last_frame: self.last_frame.clone(),
            kept_frame: self.kept_frame.clone(),
            notebook_view_drawing: self.notebook_view_drawing.clone(),
        };
        let time = self.slide_for_warm_up(sidebar, slide, into_the_slide);
        let read = self
            .library
            .notebook()
            .is_some_and(|notebook| !notebook.notes.is_empty());
        let sample_notes = (!read).then(|| sample_notes(self.wall_time(self.last_event_time)));
        self.keep_note_list_in_place_showing(time, sample_notes.as_deref());
        self.place_info_sidebar_for_frame(state, time);
        let time = shown.map_or(time, |shown| {
            if let Shown::Opened(opened) = shown {
                self.open_for_warm_up(opened, time);
            }
            HostTime(time.0 + WHOLE_SLIDE)
        });
        self.frame_time = time;
        self.notebook_view_drawing.draw_for_warm_up();
        Some(WarmUpView { time, shown, kept })
    }

    /// Draws over `display_list`, the frame of `view`, the look of a control the view shows, and puts the shell
    /// back as it was before [`Self::set_up_warm_up_view`].
    pub fn finish_warm_up_view(&mut self, view: WarmUpView, display_list: &mut DisplayList) {
        let WarmUpView { shown, kept, .. } = view;
        if let (Some(state), Some(Shown::ControlLook(look))) = (self.host_state.clone(), shown) {
            self.draw_control_look(look, &state, display_list);
        }
        self.sidebars = kept.sidebars;
        if let Some((panels, moment)) = self.sidebars.started_side_panels().zip(kept.side_panels) {
            panels.put_back(moment);
        }
        self.write_note_list_revisions();
        self.write_placed_notes_sidebar();
        self.model = kept.model;
        self.wakes = kept.wakes;
        self.requests.truncate(kept.requests_before);
        self.frame_time = kept.frame_time;
        self.last_frame = kept.last_frame;
        self.kept_frame = kept.kept_frame;
        self.notebook_view_drawing
            .put_back_after_warm_up(kept.notebook_view_drawing);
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
        if let Some(panels) = self.sidebars.started_side_panels() {
            panels.set_open(sides_of(from), started);
            panels.advance(slide_started);
            panels.set_open(sides_of(to), slide_started);
            panels.advance(drawn_at);
        }
        drawn_at
    }

    fn open_for_warm_up(&mut self, opened: Opened, time: HostTime) {
        match opened {
            Opened::NoteListFilterMenu => self.open_note_list_filter_menu(false),
            Opened::NoteDialog => self.open_note_dialog_for_warm_up(time),
            Opened::WrittenDayCalendar => self.open_written_day_calendar_for_warm_up(time),
        }
    }
}

impl NotebookShell {
    fn draw_control_look(
        &mut self,
        look: ControlLook,
        state: &HostState,
        display_list: &mut DisplayList,
    ) {
        match look {
            ControlLook::NewNoteControl {
                opacity,
                switched,
                pressed,
            } => {
                let look = NewNoteBar {
                    theme: theme_for(state),
                    opacity,
                    on: switched == Switched::On,
                    takes_pointer: true,
                    ..NewNoteBar::HIDDEN
                };
                let mut still_bar = StillViews::new(state.area, self.frame_time, || {
                    NewNoteBarValues::of(&look).view(())
                });
                if pressed == Pressed::Held {
                    show_held(&still_bar, NEW_NOTE_BAR_BUTTON);
                }
                still_bar.draw(display_list);
            }
            ControlLook::Toolbar { width, pressed } => {
                self.draw_toolbar_with_a_control_on(state, width, pressed, display_list);
            }
            ControlLook::ToolbarRowScrolledByAControlAndByPartOfOne => {
                self.draw_toolbar_row_scrolled(state, display_list);
            }
            ControlLook::SearchButtonHalfGrownIntoTheField => {
                self.draw_search_button_half_grown(state, display_list);
            }
        }
    }
}

fn show_held(still_bar: &StillViews<()>, button: &str) {
    let found = still_bar.show_held(button);
    debug_assert!(found, "the bar shows the button `{button}`");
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
