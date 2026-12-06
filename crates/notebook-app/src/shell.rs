use std::collections::HashMap;
use std::path::PathBuf;

use geometry::whole_pixels_covering;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime, PointerShape,
    ScrollerMove, TextInputDocument, ThreadWaker, WindowPlace,
};
use notebook_drawing::{BlockLayout, DEFAULT_TEXT_SIZE};
use notebook_editor::{CaretBlink, InterfaceModel, PointerSelecting};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Time};
use notebook_store::{LaunchRequest, Storage};
use notebook_view::{EstimatedPlace, NotebookView, PlacedBlock};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::new_ids::NewIds;
use crate::scroll_speed::ScrollSpeed;
use crate::service_ids::ServiceIds;
use crate::settings::BLOCKS_LAID_OUT_IN_A_FRAME;
use crate::wakes::Wakes;
use pointer::FingerInMargin;

mod advancing;
mod applying;
mod around_viewport;
mod caret;
mod chrome_fading;
mod clipboard;
mod describing;
mod dialogs;
mod drawing;
mod drawn_toolbar;
mod editing;
mod far_places;
mod far_viewport;
mod info_sidebar;
mod kept_frame;
mod keyboard_focus;
mod keys;
mod kinds;
mod list_dragging;
mod menu_bar;
mod new_note;
mod new_note_control;
mod new_note_pull;
mod note_actions;
mod note_copying;
mod note_deleting;
mod note_list;
mod note_order;
mod notebook_view_scrolling;
mod pointer;
mod revealing;
mod saving;
mod screen_events;
mod screens;
mod search;
mod selecting;
mod selection_reading;
mod sidebar_menus;
mod sidebar_strip;
mod sidebars;
mod switching_notebooks;
mod syncing;
mod text_input;
mod text_size;
mod toolbar;
mod view;
mod view_up_to_date;
mod window_place;

use clipboard::ClipboardRequests;
use drawing::LastFrame;
use kept_frame::KeptFrame;
use list_dragging::ListDrag;
use new_note_control::NewNoteControl;
use new_note_pull::PulledNewNoteControl;
use notebook_view_scrolling::NotebookViewScrolling;
use selection_reading::SelectionHeadNote;
use sidebars::ShownSidebars;
use text_input::InputStretch;
use text_size::text_size_steps;
pub use screen_events::is_app_event;
pub use screens::{Screen, WrappedScreen};
pub use toolbar::DrawnToolbarControl;
use toolbar::ShownToolbar;

/// What Notebook holds and does while its screens are wrapped controls of the view tree: the open library, the
/// interface model and the actions that change it, the storage thread's replies, and every one of today's controls.
/// Each screen reaches it through the [`WrappedScreen`] that wraps it, and [`crate::NotebookApp`] gives the kit's app
/// the events no screen takes.
#[derive(Debug)]
pub struct NotebookShell {
    library: OpenLibrary,
    fonts: Fonts,
    layout_fingerprint: [u8; 8],
    wall_clock: saving::WallClock,
    new_ids: NewIds,
    last_event_time: HostTime,
    host_state: Option<HostState>,
    model: InterfaceModel,
    chosen_default_text_size: Option<u16>,
    launch_environment: Option<TextLayoutEnvironment>,
    view: Option<NotebookView>,
    layouts: HashMap<BlockId, BlockLayout>,
    notebook_view_scrolling: NotebookViewScrolling,
    scroll_speed: ScrollSpeed,
    far_read_place: Option<EstimatedPlace>,
    found_word_shown: Option<(BlockId, std::ops::Range<usize>)>,
    kept_frame: KeptFrame,
    blocks_laid_out_in_a_frame: usize,
    layout_amount_left_in_frame: Option<usize>,
    last_frame: LastFrame,
    frame_time: HostTime,
    selection_head_note: Option<SelectionHeadNote>,
    pointer_selecting: PointerSelecting,
    finger_in_margin: Option<FingerInMargin>,
    scroller_move: Option<ScrollerMove>,
    caret_blink: CaretBlink,
    pointer_shape: Option<PointerShape>,
    text_input_started: bool,
    input_stretch: Option<InputStretch>,
    toolbar: ShownToolbar,
    list_drag: ListDrag,
    new_note_control: NewNoteControl,
    new_note_pull: PulledNewNoteControl,
    sidebars: ShownSidebars,
    keyboard_focus: interface_kit::KeyboardFocus,
    sidebars_at_first_launch: notebook_editor::OpenSidebars,
    keyboard_room: u32,
    input_viewport_place: Option<(u64, crate::caret_placing::NotesShift)>,
    wakes: Wakes,
    close_deadline: Option<HostTime>,
    clipboard: ClipboardRequests,
    service_ids: ServiceIds,
    requests: Vec<HostRequest>,
    sync: syncing::AppSync,
}

impl NotebookShell {
    /// An app that opens the library file at `library_path` through `storage`, launched at `launch_time`, making
    /// the random part of new ids from `random_seed`.
    ///
    /// It asks storage to open the file at once, without waiting, so the file opens while the host opens its window.
    #[must_use]
    pub fn new(
        storage: Storage,
        library_path: PathBuf,
        launch_time: Time,
        random_seed: u64,
    ) -> Self {
        let fonts = Fonts::bundled();
        let layout_fingerprint = fonts.layout_fingerprint();
        Self {
            library: OpenLibrary::open(storage, library_path),
            fonts,
            layout_fingerprint,
            wall_clock: saving::WallClock::running_from(launch_time),
            new_ids: NewIds::new(random_seed),
            last_event_time: HostTime::default(),
            host_state: None,
            model: InterfaceModel::new(DEFAULT_TEXT_SIZE, text_size_steps(DEFAULT_TEXT_SIZE)),
            chosen_default_text_size: None,
            launch_environment: None,
            view: None,
            layouts: HashMap::new(),
            notebook_view_scrolling: NotebookViewScrolling::default(),
            scroll_speed: ScrollSpeed::default(),
            far_read_place: None,
            found_word_shown: None,
            kept_frame: KeptFrame::default(),
            blocks_laid_out_in_a_frame: BLOCKS_LAID_OUT_IN_A_FRAME,
            layout_amount_left_in_frame: None,
            last_frame: LastFrame::default(),
            frame_time: HostTime::default(),
            selection_head_note: None,
            pointer_selecting: PointerSelecting::default(),
            finger_in_margin: None,
            scroller_move: None,
            caret_blink: CaretBlink::new(None),
            pointer_shape: None,
            text_input_started: false,
            input_stretch: None,
            toolbar: ShownToolbar::default(),
            list_drag: ListDrag::default(),
            new_note_control: NewNoteControl::default(),
            new_note_pull: PulledNewNoteControl::default(),
            sidebars: ShownSidebars::default(),
            keyboard_focus: interface_kit::KeyboardFocus::new(keyboard_focus::NOTEBOOK_VIEW),
            sidebars_at_first_launch: notebook_editor::OpenSidebars::AT_FIRST_LAUNCH,
            keyboard_room: 0,
            input_viewport_place: None,
            wakes: Wakes::default(),
            close_deadline: None,
            clipboard: ClipboardRequests::default(),
            service_ids: ServiceIds::default(),
            requests: Vec::new(),
            sync: syncing::AppSync::default(),
        }
    }

    /// The blocks loaded from storage, in notebook order.
    ///
    /// A host sees which blocks are drawn but not which are loaded, so this is how a test sees that blocks far from
    /// the viewport are let go of.
    #[must_use]
    pub fn loaded_blocks(&self) -> Vec<BlockId> {
        self.library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect()
    }

    /// The loaded blocks, in notebook order, with whether they reach either end of the notebook.
    ///
    /// A host sees the text input document but not the blocks behind it, so this is how a script sees their kinds,
    /// indents, texts and ids.
    #[must_use]
    pub fn loaded_run(&self) -> notebook_editing::LoadedRun<'_> {
        self.library.loaded_run()
    }

    /// The viewport offset, or `None` until the notebook view is open.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees how far the
    /// notebook is scrolled.
    #[must_use]
    pub fn viewport_offset(&self) -> Option<u64> {
        self.view.as_ref().map(NotebookView::viewport_offset)
    }

    /// The blocks the last frame drew, top to bottom, with their block tops.
    ///
    /// A frame holds the blocks as glyphs at their places in the viewport, so this is how a script sees their block
    /// tops.
    #[must_use]
    pub fn drawn_blocks(&self) -> &[PlacedBlock] {
        &self.last_frame.blocks
    }

    /// The numbers the last frame drew before its numbered items, top to bottom.
    ///
    /// A frame holds a number as glyphs, so this is how a script sees which numbers were drawn.
    #[must_use]
    pub fn drawn_list_numbers(&self) -> Vec<u32> {
        self.last_frame
            .blocks
            .iter()
            .filter_map(|placed| self.layouts.get(&placed.block)?.list_number())
            .collect()
    }

    fn start(&mut self, state: HostState) {
        self.host_state = Some(state);
        self.caret_blink = CaretBlink::new(state.preferences.caret_blink_interval);
        let default_text_size = self.default_text_size_on(state);
        let text_size = self.text_size_at_start(default_text_size);
        self.model = InterfaceModel::new(text_size, text_size_steps(default_text_size));
        self.open_sidebars(state, HostTime::default());
        self.take_dates_read_at_open();
        self.take_note_order_at_open();
        let environment = self.text_layout_environment(state, text_size);
        self.launch_environment = Some(environment);
        self.open_toolbar(state);
        self.open_new_note_control(state);
        self.open_new_note_pull(state);
        let blocks_per_screen = self.blocks_per_screen();
        self.library.read_at_launch(LaunchRequest {
            notebook: None,
            note_order: None,
            environment: self.storage_environment(environment),
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen,
            now: self.wall_clock.launch_time,
        });
        self.requests.push(HostRequest::Frame);
        self.close_engine_where_no_secrets_are_kept();
        self.tell_engine(notebook_sync_contract::ToEngine::Foreground);
    }

    fn change_state(&mut self, state: HostState, time: HostTime) {
        let before = self.host_state.replace(state);
        self.caret_blink
            .set_interval(state.preferences.caret_blink_interval);
        self.follow_room_with_sidebars(state, time);
        if before.map(|before| before.area.size) == Some(state.area.size) {
            self.follow_text_column();
        } else {
            let viewport_anchor = self.view.as_ref().and_then(NotebookView::viewport_anchor);
            self.lay_out_anew(viewport_anchor);
            self.note_text_column_laid_out(state);
        }
        self.follow_keyboard(before, state);
        self.requests.push(HostRequest::Frame);
    }

    fn viewport_height(&self) -> u32 {
        self.host_state
            .map_or(0, |state| whole_pixels_covering(state.area.size.height))
    }
}

impl NotebookShell {
    /// Takes a host event about the app, which no screen takes: a start, a change of the host's state, a step of the
    /// app's life, a wake, a wake from storage or sync, the window's focus or its place. It is offered first, as before
    /// the tree, to the dialog, the open menu, the search field, the note list and the scrollers.
    pub(crate) fn take_app_event(&mut self, event: HostEvent) -> EventOutcome {
        self.last_event_time = event.time;
        let outcome = self.offer_event_first(&event).unwrap_or_else(|| {
            match event.kind {
                HostEventKind::Lifecycle(lifecycle) => self.follow_lifecycle(lifecycle, event.time),
                HostEventKind::Started(state) => self.start(state),
                HostEventKind::StateChanged(state) => self.change_state(state, event.time),
                HostEventKind::Wake => return self.wake(event.time),
                HostEventKind::WokenByThread => self.take_in_what_storage_sent(),
                HostEventKind::WindowFocus(focused) => self.set_window_focus(focused, event.time),
                HostEventKind::WindowPlaced(place) => self.follow_window_place(place),
                _ => return EventOutcome::Ignored,
            }
            EventOutcome::Handled
        });
        self.remember_selection_head_note();
        outcome
    }

    fn offer_event_first(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        self.sidebars.dialog_time = self.sidebars.dialog_time.max(event.time);
        if let Some(outcome) = self.dialog_takes_event(event) {
            return Some(outcome);
        }
        if let Some(outcome) = self.open_menu_takes_event(event) {
            return Some(outcome);
        }
        if let Some(outcome) = self.search_field_takes_event(event) {
            return Some(outcome);
        }
        if !matches!(event.kind, HostEventKind::Wake)
            && let Some(outcome) = self.note_list_takes_event(event)
        {
            return Some(outcome);
        }
        self.take_scroller_move(event)
    }

    /// The text input document of the screen that has the keyboard's focus, if `screen` is that screen.
    pub(crate) fn with_text_input_of<R>(
        &mut self,
        screen: Screen,
        use_document: impl FnOnce(&mut dyn TextInputDocument) -> R,
    ) -> Option<R> {
        let document: Option<&mut dyn TextInputDocument> = match screen {
            Screen::Dialogs => self.dialog_document(),
            Screen::Sidebars if !self.dialog_shows() => self.search_field_document(),
            Screen::NotebookView
                if !self.dialog_shows()
                    && !self.search_field_has_focus()
                    && self.text_input_started =>
            {
                Some(self as &mut dyn TextInputDocument)
            }
            _ => None,
        };
        document.map(use_document)
    }

    /// Notes that the host asks for the text input document at `now`, which may be later than its last event.
    pub(crate) fn note_text_input_time(&mut self, now: HostTime) {
        self.last_event_time = self.last_event_time.max(now);
    }

    /// Moves every request the app queued onto the end of `requests`, oldest first.
    pub(crate) fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.follow_search_field(self.last_event_time);
        self.drain_scroll_requests();
        self.drain_sidebar_requests();
        self.wakes.ask_for_the_earliest(&mut self.requests);
        requests.append(&mut self.requests);
    }

    /// Where the window opens, as the library file saved it.
    pub(crate) fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.saved_window_place()
    }

    /// Takes the way storage and sync wake the interface thread.
    pub(crate) fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.wake_on_replies_and_engine_messages(waker);
    }
}
