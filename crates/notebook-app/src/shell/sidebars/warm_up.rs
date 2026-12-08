use std::time::Duration;

use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{
    HostState, HostTime, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};
use notebook_drawing::NEW_NOTE_PULL;
use notebook_editor::{InterfaceModel, OpenSidebars, Sidebar};
use notebook_model::{Formats, Id, NoteId, Time};
use notebook_store::NoteSummary;
use notebook_toolbar::{SelectionHolds, Toolbar, ToolbarState};

mod note_dialog;
mod toolbar_row_and_written_day;

use super::{ShownSidebars, sides_of};
use crate::shell::NotebookShell;
use crate::shell::drawing::{LastFrame, NotebookViewDrawing};
use crate::shell::kept_frame::KeptFrame;
use crate::shell::toolbar::{theme_for, toolbar_width};
use crate::wakes::Wakes;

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
    NoteOrderMenu,
    NoteDialog,
    WrittenDayCalendar,
}

const OPENED_OVER_THE_OPEN_NOTES_SIDEBAR: [Opened; 2] = [Opened::NoteOrderMenu, Opened::NoteDialog];
const OPENED_LAST_OVER_THE_OPEN_INFO_SIDEBAR: [Opened; 1] = [Opened::WrittenDayCalendar];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointed {
    Hovered,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarControl {
    FirstShownOn,
    SecondShownOffOrTheFirstWhenTheBarShowsOne,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PointedToolbarControl {
    how: Pointed,
    control: ToolbarControl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ControlLook {
    NewNoteControl {
        opacity: u8,
        switched: Switched,
        pointed: Option<Pointed>,
    },
    Toolbar {
        width: ToolbarWidth,
        pointed: Option<PointedToolbarControl>,
    },
    ToolbarRowScrolledByAControlAndByPartOfOne,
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
const PART_OF_A_LINE: f32 = 4.0;

const NEW_NOTE_ROW_PULLED_ARMED: ControlLook = ControlLook::NewNoteControl {
    opacity: NEW_NOTE_PULL.opacity_when_armed,
    switched: if NEW_NOTE_PULL.on_when_armed {
        Switched::On
    } else {
        Switched::Off
    },
    pointed: None,
};

const fn new_note_control(
    opacity: u8,
    switched: Switched,
    pointed: Option<Pointed>,
) -> ControlLook {
    ControlLook::NewNoteControl {
        opacity,
        switched,
        pointed,
    }
}

const fn toolbar(width: ToolbarWidth, pointed: Option<PointedToolbarControl>) -> ControlLook {
    ControlLook::Toolbar { width, pointed }
}

const fn pointed_toolbar_control(how: Pointed, control: ToolbarControl) -> PointedToolbarControl {
    PointedToolbarControl { how, control }
}

const CONTROL_LOOKS_CHEAPEST_FIRST: [(ControlLook, ShownWith); 10] = [
    (
        new_note_control(u8::MAX, Switched::Off, None),
        ShownWith::APointerNotAFinger,
    ),
    (
        new_note_control(NEW_NOTE_CONTROL_FADING, Switched::Off, None),
        ShownWith::AnyPointer,
    ),
    (
        new_note_control(u8::MAX, Switched::Off, Some(Pointed::Hovered)),
        ShownWith::APointerNotAFinger,
    ),
    (
        new_note_control(u8::MAX, Switched::Off, Some(Pointed::Held)),
        ShownWith::APointerNotAFinger,
    ),
    (NEW_NOTE_ROW_PULLED_ARMED, ShownWith::AFinger),
    (toolbar(ToolbarWidth::Whole, None), ShownWith::AnyPointer),
    (
        toolbar(ToolbarWidth::Half, None),
        ShownWith::APointerNotAFinger,
    ),
    (
        toolbar(
            ToolbarWidth::Whole,
            Some(pointed_toolbar_control(
                Pointed::Hovered,
                ToolbarControl::FirstShownOn,
            )),
        ),
        ShownWith::APointerNotAFinger,
    ),
    (
        toolbar(
            ToolbarWidth::Whole,
            Some(pointed_toolbar_control(
                Pointed::Held,
                ToolbarControl::SecondShownOffOrTheFirstWhenTheBarShowsOne,
            )),
        ),
        ShownWith::AnyPointer,
    ),
    (
        ControlLook::ToolbarRowScrolledByAControlAndByPartOfOne,
        ShownWith::AnyPointer,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Opened(Opened),
    ControlLook(ControlLook),
}

fn shown_over_an_open_sidebar(primary_pointer: PointerKind) -> impl Iterator<Item = Shown> {
    let opened = OPENED_OVER_THE_OPEN_NOTES_SIDEBAR
        .into_iter()
        .map(Shown::Opened);
    let looks = CONTROL_LOOKS_CHEAPEST_FIRST
        .into_iter()
        .filter(move |(_, shown_with)| shown_with.holds_for(primary_pointer))
        .map(|(look, _)| Shown::ControlLook(look));
    let opened_last = OPENED_LAST_OVER_THE_OPEN_INFO_SIDEBAR
        .into_iter()
        .map(Shown::Opened);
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
        let state = self.host_state?;
        let (sidebar, slide, into_the_slide, shown) =
            if let Some(&(sidebar, slide, into_the_slide)) = VIEWS.get(number) {
                (sidebar, slide, into_the_slide, None)
            } else {
                let shown = shown_over_an_open_sidebar(state.abilities.primary_pointer)
                    .nth(number - VIEWS.len())?;
                let sidebar = if shown == Shown::Opened(Opened::WrittenDayCalendar) {
                    Sidebar::Info
                } else {
                    Sidebar::Notes
                };
                (sidebar, Slide::Opening, WHOLE_SLIDE, Some(shown))
            };
        let kept = KeptForWarmUp {
            sidebars: self.sidebars.clone(),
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
                self.open_for_warm_up(opened);
            }
            HostTime(time.0 + WHOLE_SLIDE)
        });
        self.frame_time = time;
        self.notebook_view_drawing.draw_for_warm_up();
        Some(WarmUpView { time, shown, kept })
    }

    /// Draws over `display_list`, the frame of `view`, the dialog or the look of a control the view shows, and puts
    /// the shell back as it was before [`Self::set_up_warm_up_view`].
    pub fn finish_warm_up_view(&mut self, view: WarmUpView, display_list: &mut DisplayList) {
        let WarmUpView { time, shown, kept } = view;
        if let Some(state) = self.host_state {
            match shown {
                Some(Shown::Opened(Opened::NoteDialog)) => {
                    self.draw_note_dialog(state, time, display_list);
                }
                Some(Shown::ControlLook(look)) => {
                    self.draw_control_look(look, state, time, display_list);
                }
                _ => {}
            }
        }
        self.sidebars = kept.sidebars;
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
        if let Some(sidebars) = self.sidebars.sidebars.as_mut() {
            sidebars.set_open(sides_of(from), started);
            sidebars.advance(slide_started);
            sidebars.set_open(sides_of(to), slide_started);
            sidebars.advance(drawn_at);
        }
        drawn_at
    }

    fn open_for_warm_up(&mut self, opened: Opened) {
        match opened {
            Opened::NoteOrderMenu => self.open_note_order_menu(false),
            Opened::NoteDialog => {}
            Opened::WrittenDayCalendar => self.open_written_day_calendar_for_warm_up(),
        }
    }
}

impl NotebookShell {
    fn draw_control_look(
        &mut self,
        look: ControlLook,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let primary_pointer = state.abilities.primary_pointer;
        match look {
            ControlLook::NewNoteControl {
                opacity,
                switched,
                pointed,
            } => {
                let mut row = Self::new_note_row(state);
                row.place_at(Point::new(0.0, 0.0));
                row.set_on(0, switched == Switched::On);
                if let Some(how) = pointed
                    && let Some(control) = row.control_rect(0)
                {
                    row.handle_pointer(&pointed_at_middle_of(control, how, primary_pointer));
                }
                row.draw_faded(opacity, display_list);
            }
            ControlLook::Toolbar { width, pointed } => {
                let mut toolbar = self.toolbar_on_for_warm_up(state);
                let whole_width = toolbar_width(state);
                toolbar.arrange_within(match width {
                    ToolbarWidth::Whole => whole_width,
                    ToolbarWidth::Half => whole_width / 2.0,
                });
                toolbar.place_at(
                    Point::new(0.0, 0.0),
                    Rect::new(Point::new(0.0, 0.0), state.area.size),
                );
                if let Some(pointed) = pointed
                    && let Some(control) = toolbar_control_rect(&toolbar, pointed.control)
                {
                    toolbar.handle_pointer(
                        &pointed_at_middle_of(control, pointed.how, primary_pointer),
                        time,
                    );
                }
                toolbar.draw_bar(display_list);
            }
            ControlLook::ToolbarRowScrolledByAControlAndByPartOfOne => {
                self.draw_toolbar_row_scrolled(state, time, display_list);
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

fn toolbar_control_rect(toolbar: &Toolbar, control: ToolbarControl) -> Option<Rect> {
    let in_the_bar = toolbar.control_rects();
    let first = in_the_bar.first().map(|&(_, rect)| rect);
    match control {
        ToolbarControl::FirstShownOn => first,
        ToolbarControl::SecondShownOffOrTheFirstWhenTheBarShowsOne => {
            in_the_bar.get(1).map(|&(_, rect)| rect).or(first)
        }
    }
}

fn pointed_at_middle_of(control: Rect, how: Pointed, primary_pointer: PointerKind) -> PointerEvent {
    let (kind, phase) = match how {
        Pointed::Hovered => (PointerKind::Mouse, PointerPhase::Move),
        Pointed::Held => (primary_pointer, PointerPhase::Down),
    };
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
