use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use geometry::whole_pixels_covering;
use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostRequest, HostState, HostTime, PointerKind,
    PointerShape, ScrollerMove, ThreadWaker, WindowPlace,
};
use interface_kit::FocusRequestWithRaise;
use notebook_drawing::{BlockLayout, TextLayoutEnvironment};
use notebook_editor::{CaretBlink, EasingText, InterfaceModel, NoteDateHold, PointerSelecting};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Time};
use notebook_store::{LaunchRequest, Storage};
use notebook_view::{EstimatedPlace, NotebookView, PlacedBlock};
use text_layout::Fonts;

use crate::new_ids::NewIds;
use crate::scroll_speed::ScrollSpeed;
use crate::service_ids::ServiceIds;
use crate::settings::BLOCKS_LAID_OUT_IN_A_FRAME;
use crate::wakes::Wakes;

mod advancing;
mod applying;
mod around_viewport;
mod caret;
mod chrome_fading;
mod clipboard;
mod context_menu;
mod controls_by_key;
mod custom_note_date_format;
mod drawing;
mod drawn_toolbar;
mod editing;
mod far_places;
mod far_viewport;
mod following_focus;
mod info_sidebar;
mod info_sidebar_controls;
mod kept_frame;
mod keys;
mod kinds;
mod list_dragging;
mod looking_up;
mod menu_bar;
mod new_note;
mod new_note_control;
mod new_note_pull;
mod note_actions;
mod note_copying;
mod note_date_selecting;
mod note_dates;
mod note_deleting;
mod note_list;
mod note_order;
mod notebook_view_events;
mod notebook_view_scrolling;
mod notes_sidebar_controls;
mod openers_gone;
mod placed_notes_sidebar;
mod platform_replacements;
mod pointer;
mod revealing;
mod saving;
mod search;
mod selecting;
mod selection_handles;
mod selection_reading;
mod settings_in_effect;
mod sidebar_dialogs;
mod sidebar_menus;
mod sidebar_strip;
mod sidebars;
mod spelling;
mod spelling_menu;
mod switching_notebooks;
mod syncing;
mod tap_on_misspelled_word;
mod text_input;
mod text_size;
mod time_away;
mod toolbar;
mod undoing;
mod view;
mod view_up_to_date;
mod window_place;

use clipboard::ClipboardRequests;
pub use context_menu::ContextMenuItem;
pub use controls_by_key::ControlUsedByKey;
pub use drawing::CoveredTopFade;
use drawing::{LastFrame, NotebookViewDrawing};
pub use following_focus::NOTEBOOK_VIEW;
pub use info_sidebar::INFO_SIDEBAR;
use kept_frame::KeptFrame;
use list_dragging::ListDrag;
use new_note_control::NewNoteControl;
use new_note_pull::PulledNewNoteControl;
pub use note_list::NoteListLookSources;
pub use notebook_view_events::is_taken_by_the_app;
use notebook_view_scrolling::NotebookViewScrolling;
pub use search::{SearchAsked, SearchRequestWaiting, ask_for_search};
use selection_reading::SelectionHeadNote;
pub use settings_in_effect::type_settings_in;
pub use sidebar_strip::{STRIP_SHARES, StripBottomFade};
use sidebars::ShownSidebars;
pub use sidebars::{side_of, side_panels_sizes};
pub use spelling_menu::SpellingMenuItem;
use text_input::InputStretch;
pub use toolbar::DrawnToolbarControl;
use toolbar::ShownToolbar;

/// What Notebook holds and does behind the kit's views and the notebook view's leaf: the open library, the interface
/// model and the actions that change it, the storage thread's replies, and what each part of the interface shows.
/// The notebook view's leaf reaches it through the shared handle it holds, and [`crate::NotebookApp`] gives the kit's
/// app the events no view takes.
#[derive(Debug)]
pub struct NotebookShell {
    library: OpenLibrary,
    fonts: Fonts,
    layout_fingerprint: text_size::FamilyFingerprint,
    wall_clock: saving::WallClock,
    new_ids: NewIds,
    last_event_time: HostTime,
    host_state: Option<Rc<HostState>>,
    model: InterfaceModel,
    settings: settings_in_effect::ShellSettings,
    launch_environment: Option<TextLayoutEnvironment>,
    view: Option<NotebookView>,
    layouts: HashMap<BlockId, BlockLayout>,
    loaded_blocks_revision_of_laid_out_run: Option<u64>,
    notebook_view_scrolling: NotebookViewScrolling,
    scroll_speed: ScrollSpeed,
    far_read_place: Option<EstimatedPlace>,
    found_word_shown: Option<(BlockId, std::ops::Range<usize>)>,
    kept_frame: KeptFrame,
    blocks_laid_out_in_a_frame: usize,
    layout_amount_left_in_frame: Option<usize>,
    last_frame: LastFrame,
    notebook_view_drawing: NotebookViewDrawing,
    frame_time: HostTime,
    selection_head_note: Option<SelectionHeadNote>,
    pointer_selecting: PointerSelecting,
    pointers_down: pointer::PointersDown,
    note_date_hold: NoteDateHold,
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
    kit_focus: Option<interface_kit::ControlId>,
    focus_request_with_raise: FocusRequestWithRaise,
    note_list_offset: Option<reactive_values::Reactive<f64>>,
    note_list_revisions: Option<note_list::NoteListRevisions>,
    placed_notes_sidebar: Option<placed_notes_sidebar::PlacedNotesSidebar>,
    search: search::SearchKept,
    sidebars_at_first_launch: notebook_editor::OpenSidebars,
    keyboard_room: u32,
    easing_text: EasingText,
    input_viewport_place: Option<(u64, notebook_drawing::NotesShift)>,
    text_input_owed_a_change: bool,
    wakes: Wakes,
    time_away: time_away::TimeAway,
    clipboard: ClipboardRequests,
    context_menu: Option<context_menu::ContextMenu>,
    spelling: spelling::Spelling,
    menu_bar: menu_bar::ShownMenuBar,
    service_ids: ServiceIds,
    requests: Vec<HostRequest>,
    sync: syncing::AppSync,
}

impl NotebookShell {
    /// The shell of an app that opens the library file at `library_path` through `storage`, launched at `launch_time`, making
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
        Self {
            library: OpenLibrary::open(storage, library_path),
            layout_fingerprint: text_size::FamilyFingerprint::of_inter(&fonts),
            fonts,
            wall_clock: saving::WallClock::running_from(launch_time),
            new_ids: NewIds::new(random_seed),
            last_event_time: HostTime::default(),
            host_state: None,
            model: InterfaceModel::new(),
            settings: settings_in_effect::ShellSettings::default(),
            launch_environment: None,
            view: None,
            layouts: HashMap::new(),
            loaded_blocks_revision_of_laid_out_run: None,
            notebook_view_scrolling: NotebookViewScrolling::default(),
            scroll_speed: ScrollSpeed::default(),
            far_read_place: None,
            found_word_shown: None,
            kept_frame: KeptFrame::default(),
            blocks_laid_out_in_a_frame: BLOCKS_LAID_OUT_IN_A_FRAME,
            layout_amount_left_in_frame: None,
            last_frame: LastFrame::default(),
            notebook_view_drawing: NotebookViewDrawing::default(),
            frame_time: HostTime::default(),
            selection_head_note: None,
            pointer_selecting: PointerSelecting::default(),
            pointers_down: pointer::PointersDown::default(),
            note_date_hold: NoteDateHold::default(),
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
            kit_focus: None,
            focus_request_with_raise: FocusRequestWithRaise::for_text_control(NOTEBOOK_VIEW),
            note_list_offset: None,
            note_list_revisions: None,
            placed_notes_sidebar: None,
            search: search::SearchKept::default(),
            sidebars_at_first_launch: notebook_editor::OpenSidebars::AT_FIRST_LAUNCH,
            keyboard_room: 0,
            easing_text: EasingText::default(),
            input_viewport_place: None,
            text_input_owed_a_change: false,
            wakes: Wakes::default(),
            time_away: time_away::TimeAway::default(),
            clipboard: ClipboardRequests::default(),
            context_menu: None,
            spelling: spelling::Spelling::default(),
            menu_bar: menu_bar::ShownMenuBar::default(),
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

    fn start(&mut self, state: &HostState) {
        self.host_state = Some(Rc::new(state.clone()));
        self.caret_blink = CaretBlink::new(state.preferences.caret_blink_interval);
        self.follow_time_zone(None, state);
        let now = self.wall_time(self.last_event_time);
        let opens_at = self.choose_launch_place(now);
        self.open_sidebars(state, HostTime::default());
        self.take_dates_read_at_open();
        self.take_note_order_at_open();
        let environment = self.text_layout_environment(state);
        self.launch_environment = Some(environment);
        self.open_toolbar(state);
        self.open_new_note_control(state);
        self.open_new_note_pull(state);
        let blocks_per_screen = self.blocks_per_screen();
        self.library.read_at_launch(LaunchRequest {
            opens_at,
            notebook: None,
            note_order: None,
            environment: self.storage_environment(environment),
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen,
            now,
        });
        self.requests.push(HostRequest::Frame);
        self.close_engine_where_no_secrets_are_kept();
        self.tell_engine(notebook_sync_contract::ToEngine::Foreground);
    }

    fn primary_pointer_is_a_finger(&self) -> bool {
        self.primary_pointer() == PointerKind::Finger
    }

    fn change_state(&mut self, state: &HostState, time: HostTime) {
        let before = self.host_state.replace(Rc::new(state.clone()));
        self.caret_blink
            .set_interval(state.preferences.caret_blink_interval);
        self.follow_time_zone(before.as_deref(), state);
        self.follow_room_with_sidebars(state, time);
        self.keep_marked_row_clear_of_the_first_covered_parts(state, time);
        if before.as_ref().map(|before| before.area.size) == Some(state.area.size) {
            self.follow_text_column();
        } else {
            let viewport_anchor = self.view.as_ref().and_then(NotebookView::viewport_anchor);
            self.lay_out_anew(viewport_anchor);
            self.note_text_column_laid_out(state);
        }
        self.follow_appearance(before.as_deref(), state);
        self.follow_keyboard(before.as_deref(), state, time);
        self.follow_sheet(before.as_deref(), state, time);
        self.follow_platforms_typing_switches(state);
        self.requests.push(HostRequest::Frame);
    }

    /// The host's state, or `None` before its first.
    #[must_use]
    pub fn host_state(&self) -> Option<&HostState> {
        self.host_state.as_deref()
    }

    fn host_state_is(&self, holds: impl FnOnce(&HostState) -> bool) -> bool {
        self.host_state().is_some_and(holds)
    }

    fn viewport_height(&self) -> u32 {
        self.host_state
            .as_ref()
            .map_or(0, |state| whole_pixels_covering(state.area.size.height))
    }
}

impl NotebookShell {
    pub(crate) fn take_app_event(&mut self, event: &HostEvent) -> EventOutcome {
        self.last_event_time = event.time;
        if matches!(
            event.kind,
            HostEventKind::Started(_) | HostEventKind::Lifecycle(_)
        ) {
            self.read_wall_clock(event.time);
        }
        let outcome = self.take_with_own_outcome(event).unwrap_or_else(|| {
            match event.kind {
                HostEventKind::Lifecycle(lifecycle) => self.follow_lifecycle(lifecycle, event.time),
                HostEventKind::Started(ref state) => self.start(state),
                HostEventKind::StateChanged(ref state) => self.change_state(state, event.time),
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

    fn take_with_own_outcome(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        self.take_scroller_move(event)
            .or_else(|| self.take_menu_bar_choice(event))
            .or_else(|| self.take_service_reply_left_by_the_leaves(event))
    }

    pub(crate) fn notebook_view_holds_text_input(&self) -> bool {
        !self.dialog_or_settings_pane_shows()
            && !self.search_field_has_focus()
            && self.text_input_started
    }

    pub(crate) fn note_event_time(&mut self, now: HostTime) {
        self.last_event_time = self.last_event_time.max(now);
    }

    pub(crate) fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.drain_notebook_scroll_requests();
        self.drain_sidebar_requests();
        self.wakes.ask_for_the_earliest(&mut self.requests);
        requests.append(&mut self.requests);
    }

    pub(crate) fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.saved_window_place()
    }

    pub(crate) fn wake_from_threads_with(&self, waker: ThreadWaker) {
        self.wake_on_replies_and_engine_messages(waker);
    }
}
