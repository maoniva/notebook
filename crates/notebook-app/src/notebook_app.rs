use std::collections::HashMap;
use std::path::PathBuf;

use geometry::{Point, Rect, whole_pixels_covering};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, Lifecycle, PointerShape, ScrollEvent, ScrollReason, TextInputDocument,
    ThreadWaker, WindowPlace,
};
use notebook_drawing::{
    BlockLayout, ViewportContents, draw_caret, draw_composing_underlines, draw_paper,
    draw_viewport_with_moved_blocks,
};
use notebook_editor::{CaretBlink, ClickCounting, ViewportScrolling};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Selection, Time};
use notebook_store::{LaunchRequest, ReplyWake, Storage};
use notebook_view::{NotebookView, PlacedBlock};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::block_layouts::LayingOut;
use crate::environment::{body_line_height, text_layout_environment};
use crate::new_ids::NewIds;
use crate::scroll_speed::ScrollSpeed;
use crate::service_ids::ServiceIds;
use crate::settings::{BLOCKS_LAID_OUT_IN_A_FRAME, DEFAULT_TEXT_SIZE};
use crate::wakes::Wakes;

mod around_viewport;
mod caret;
mod clipboard;
mod editing;
mod far_places;
mod far_viewport;
mod formatting;
mod kept_frame;
mod keys;
mod kinds;
mod list_dragging;
mod new_note;
mod new_note_control;
mod new_note_pull;
mod pointer;
mod revealing;
mod saving;
mod scroller;
mod selecting;
mod text_input;
mod text_size;
mod toolbar;
mod undoing;
mod view;
mod view_up_to_date;
mod window_place;

use clipboard::ClipboardRequests;
use formatting::HeldTypingFormat;
use list_dragging::ListDrag;
use new_note_control::NewNoteControl;
use new_note_pull::PulledNewNoteControl;
use scroller::KnownScroller;
use selecting::PointerSelecting;
use text_input::{InputStretch, OpenComposition};
pub use toolbar::DrawnToolbarControl;
use toolbar::ShownToolbar;

/// Notebook, as an app any host can run.
///
/// It is given the storage thread and the path of the library file when it is made, the time it launched and a random
/// seed, since it reads no clock and makes no random numbers of its own: a block an edit makes takes its id from the
/// launch time plus the host's time since it started, and from numbers made from the seed. It reads at launch once the host has started and reported the app area's
/// size, and from then on reads blocks ahead of the scroll, further ahead the faster it goes. It never waits for a
/// read while it scrolls or draws a frame: the storage thread wakes it through the host when a reply is ready, it
/// lays out at most a frame's amount of the blocks that came in each frame, nearest the viewport first, and where
/// blocks are not in yet a frame draws the paper of their notes. It waits for storage only at launch, for a save, at
/// close, and when a key needs blocks that are not loaded.
///
/// Once the notebook view opens it puts the caret at launch: at the end of the viewport anchor's block when no
/// anchor was saved, and otherwise at the start of the first block whose top is in the viewport. A primary press of
/// the mouse moves it, and so do the keys and text commands that name the actions that move the caret or extend the
/// selection, after which the viewport moves as little as it must to show the selection head. The keys for the
/// start and the end of the notebook load the blocks there in place of those loaded and jump the viewport to them,
/// and Select All loads the note the caret is in and selects all of it. Dragging selects, a double or triple click
/// selects a word or a block, Shift with a press extends the selection, and dragging past the viewport scrolls
/// toward the pointer. It draws the caret unless the host does, blinking while the window has the keyboard's focus,
/// and the selection unless the host does. Where the platform runs the selection gestures, the app starts none of
/// its own and takes the selection the platform sets through the text input document; asked what lies under a point,
/// it names the toolbar and list markers controls and the rest of a block text. While an on-screen keyboard covers
/// part of the app area, the viewport moves to keep the caret as far above it as the toolbar reaches below a caret,
/// frame by frame as the keyboard moves, and the notebook view keeps that much room below the last note.
///
/// A list item drags with its child blocks from its list marker: a mouse lifts it by pressing the marker and moving,
/// a finger by holding the marker for 400 ms. A release drops it as one edit; Escape, the platform cancelling the
/// touch or a second finger put it back.
///
/// Once the caret is placed it starts text input, and is its own text input document: the platform's typing replaces
/// the selection through it, and the keys and text commands that split a block and delete edit the blocks too. Each
/// edit is planned into a patch, applied to the open library, and the changed blocks are laid out again. The library
/// records it as an undo step, and Undo and Redo apply a step's patches the same way, reading its note first when its
/// blocks are not loaded and moving the viewport just far enough to show the selection they put back. A format action
/// sets or clears its format over the selection as one undo step, and at a caret changes the typing format, which
/// lasts while typing moves the caret and ends when anything else moves it. After a press, or a selection the
/// platform's gestures make, the toolbar floats beside the selection, until typing, a key that moves the caret or a
/// scroll by the person hides it; it stays still while the person formats, and releasing a press on one of its
/// controls runs that control's action as its key does.
///
/// Copy and cut write the selection to the clipboard as a fragment in the app's own format, with its plain text
/// beside it, and cut deletes the selection as an undo step of its own. Paste asks the host to read the clipboard,
/// and once the reply comes puts the fragment it holds in place of the selection then, in the note at the caret, as
/// one undo step whatever its size.
///
/// The new note action adds a note with one empty body block at the end of the notebook, or goes to the newest note
/// when it is blank, and jumps the viewport so that the note's view starts at the top of the viewport. A library that
/// holds no notebook gets one named "Notebook" once the read at launch finds none, and a notebook with no note gets
/// its first note. Unless the pointer is a finger, the new note control sits at the end of the notebook view, below the
/// last note, in room the notebook view keeps for it; it fades in while the mouse is over that room, and releasing a
/// press on it runs the new note action. With a finger, on a host that owns its scroller, pulling the notebook past
/// its end far enough arms the new note action and letting go runs it; the control shows the pull in the room past
/// the end, and a host that plays haptics is asked for one as the pull arms and disarms.
///
/// The open library saves the unsaved blocks 800 ms after the last edit, through a wake it asks the host for, and
/// at once when the app leaves the screen; when the person asks to close the window it saves and asks the host to
/// close once storage has answered. A save carries the exact note heights and the viewport anchor, and the app
/// waits for its answer; one storage refuses is tried again 5 s later. An input method's composing text is drawn in
/// its block, underlined, and goes into it as one edit and one undo step when the composition ends, which a press, a
/// key the app acts on, leaving the screen or closing makes happen first.
///
/// It lays out at the text size the library file holds for this device, read while the host opens its window, or
/// at 13 px when none is saved. The keys for a larger, a smaller and the default text size step through the sizes
/// from 11 to 24 px, lay out every block again, and keep the caret's block where it is on screen when the caret is in
/// view, and the viewport anchor otherwise. The size is saved like an edit.
///
/// The host's question of where to open the window is answered with the place saved in the library file, and the place
/// the host reports is saved with the next save.
#[derive(Debug)]
pub struct NotebookApp {
    library: OpenLibrary,
    fonts: Fonts,
    layout_fingerprint: [u8; 8],
    launch_time: Time,
    new_ids: NewIds,
    last_event_time: HostTime,
    host_state: Option<HostState>,
    text_size: u16,
    default_text_size: u16,
    launch_environment: Option<TextLayoutEnvironment>,
    view: Option<NotebookView>,
    layouts: HashMap<BlockId, BlockLayout>,
    scrolling: ViewportScrolling,
    scroll_speed: ScrollSpeed,
    far_read_top_in_note: Option<u64>,
    last_frame: Option<Frame>,
    bringing_in_far_place: bool,
    drawn_frame_kept: bool,
    blocks_laid_out_in_a_frame: usize,
    layout_amount_left_in_frame: Option<usize>,
    drawn_blocks: Vec<PlacedBlock>,
    drawn_paper_in_place_of_blocks: u32,
    drawn_scrolled_distance: i64,
    scroller: Option<KnownScroller>,
    selection: Option<Selection>,
    pointer_selecting: Option<PointerSelecting>,
    click_counting: ClickCounting,
    caret_goal: Option<f32>,
    held_typing_format: Option<HeldTypingFormat>,
    scroller_move_reason: Option<ScrollReason>,
    drawn_bounce: i32,
    caret_blink: CaretBlink,
    drawn_caret: Option<Rect>,
    pointer_shape: Option<PointerShape>,
    text_input_started: bool,
    input_stretch: Option<InputStretch>,
    toolbar: ShownToolbar,
    list_drag: ListDrag,
    new_note_control: NewNoteControl,
    new_note_pull: PulledNewNoteControl,
    keyboard_room: u32,
    composition: Option<OpenComposition>,
    input_viewport_place: Option<(u64, i32)>,
    wakes: Wakes,
    clipboard: ClipboardRequests,
    service_ids: ServiceIds,
    requests: Vec<HostRequest>,
}

impl NotebookApp {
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
            launch_time,
            new_ids: NewIds::new(random_seed),
            last_event_time: HostTime::default(),
            host_state: None,
            text_size: DEFAULT_TEXT_SIZE,
            default_text_size: DEFAULT_TEXT_SIZE,
            launch_environment: None,
            view: None,
            layouts: HashMap::new(),
            scrolling: ViewportScrolling::default(),
            scroll_speed: ScrollSpeed::default(),
            far_read_top_in_note: None,
            last_frame: None,
            bringing_in_far_place: false,
            drawn_frame_kept: false,
            blocks_laid_out_in_a_frame: BLOCKS_LAID_OUT_IN_A_FRAME,
            layout_amount_left_in_frame: None,
            drawn_blocks: Vec::new(),
            drawn_paper_in_place_of_blocks: 0,
            drawn_scrolled_distance: 0,
            scroller: None,
            selection: None,
            pointer_selecting: None,
            click_counting: ClickCounting::default(),
            caret_goal: None,
            held_typing_format: None,
            scroller_move_reason: None,
            drawn_bounce: 0,
            caret_blink: CaretBlink::new(None),
            drawn_caret: None,
            pointer_shape: None,
            text_input_started: false,
            input_stretch: None,
            toolbar: ShownToolbar::default(),
            list_drag: ListDrag::default(),
            new_note_control: NewNoteControl::default(),
            new_note_pull: PulledNewNoteControl::default(),
            keyboard_room: 0,
            composition: None,
            input_viewport_place: None,
            wakes: Wakes::default(),
            clipboard: ClipboardRequests::default(),
            service_ids: ServiceIds::default(),
            requests: Vec::new(),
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
        &self.drawn_blocks
    }

    /// How far scrolling had moved the viewport through the notebook when the last frame was drawn, towards the end
    /// when positive, counted from when the notebook view opened.
    ///
    /// Keeping the viewport anchor moves the viewport offset without counting here, so this is how a script sees that
    /// what moved on screen from one frame to the next moved only by scrolling.
    #[must_use]
    pub const fn drawn_scrolled_distance(&self) -> i64 {
        self.drawn_scrolled_distance
    }

    /// The numbers the last frame drew before its numbered items, top to bottom.
    ///
    /// A frame holds a number as glyphs, so this is how a script sees which numbers were drawn.
    #[must_use]
    pub fn drawn_list_numbers(&self) -> Vec<u32> {
        self.drawn_blocks
            .iter()
            .filter_map(|placed| self.layouts.get(&placed.block)?.list_number())
            .collect()
    }

    fn start(&mut self, state: HostState) {
        self.host_state = Some(state);
        self.caret_blink = CaretBlink::new(state.preferences.caret_blink_interval);
        self.text_size = self.text_size_at_start();
        let environment = text_layout_environment(state, self.text_size);
        self.scrolling = scrolling_for(state, self.text_size);
        self.launch_environment = Some(environment);
        self.open_toolbar(state);
        self.open_new_note_control(state);
        self.open_new_note_pull(state);
        let blocks_per_screen = self.blocks_per_screen();
        self.library.read_at_launch(LaunchRequest {
            environment: self.storage_environment(environment),
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen,
            now: self.launch_time,
        });
        self.requests.push(HostRequest::Frame);
    }

    fn change_state(&mut self, state: HostState) {
        let before = self.host_state.replace(state);
        self.caret_blink
            .set_interval(state.preferences.caret_blink_interval);
        let scrolling = |state| scrolling_for(state, self.text_size);
        if before.map(scrolling) != Some(scrolling(state)) {
            self.scrolling = scrolling(state);
        }
        if before.map(|before| before.area.size) != Some(state.area.size) {
            let anchor = self.view.as_ref().and_then(NotebookView::viewport_anchor);
            self.lay_out_anew(anchor);
        }
        self.follow_keyboard(before, state);
        self.requests.push(HostRequest::Frame);
    }

    fn scroll(&mut self, scroll: ScrollEvent, time: HostTime) {
        self.withdraw_toolbar();
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if self.scrolling.scroll(view, scroll, time) {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn follow_momentum(&mut self, time: HostTime) {
        self.follow_storage(LayingOut::OnlyBlocksLaidOut);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        self.wakes.momentum = None;
        match self.scrolling.follow_momentum(view, time) {
            Some(HostRequest::WakeAt(wake_at)) => self.wakes.momentum = Some(wake_at),
            Some(request) => self.requests.push(request),
            None => {}
        }
    }

    fn viewport_height(&self) -> u32 {
        self.host_state
            .map_or(0, |state| whole_pixels_covering(state.area.size.height))
    }

    fn blocks_per_screen(&self) -> u32 {
        self.viewport_height()
            .div_ceil(u32::from(body_line_height(self.text_size).max(1)))
            + 1
    }
}

impl App for NotebookApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.last_event_time = event.time;
        match event.kind {
            HostEventKind::Started(state) => self.start(state),
            HostEventKind::StateChanged(state) => self.change_state(state),
            HostEventKind::Scroll(scroll) => self.scroll(scroll, event.time),
            HostEventKind::Wake => return self.wake(event.time),
            HostEventKind::WokenByThread => self.take_in_what_storage_sent(),
            HostEventKind::WindowFocus(focused) => self.set_window_focus(focused, event.time),
            HostEventKind::Pointer(pointer) => return self.handle_pointer(pointer, event.time),
            HostEventKind::Key(ref key) => return self.handle_key(key, event.time),
            HostEventKind::TextCommand(command) => {
                return self.handle_text_command(command, event.time);
            }
            HostEventKind::ServiceReply { id, result } => {
                return self.take_service_reply(id, result, event.time);
            }
            HostEventKind::ScrollerMoved { offset, motion } if self.owns_scroller() => {
                self.withdraw_toolbar_for_scroller(motion);
                self.follow_scroller(offset);
                return self.follow_new_note_pull(motion, event.time);
            }
            HostEventKind::Lifecycle(Lifecycle::Foreground) => {
                self.requests.push(HostRequest::Frame);
            }
            HostEventKind::Lifecycle(Lifecycle::Background) => self.save_on_leaving(event.time),
            HostEventKind::Lifecycle(Lifecycle::CloseRequested) => {
                self.save_and_close(event.time);
            }
            HostEventKind::WindowPlaced(place) => self.follow_window_place(place),
            _ => return EventOutcome::Ignored,
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.follow_momentum(request.time);
        self.scroll_while_selecting(request.time);
        self.load_around_viewport(request.time);
        let _ = self.follow_pointer_with_selection_head();
        self.keep_scrolling_while_selecting();
        self.tell_scroller();
        let state = self
            .host_state
            .expect("a host draws a frame only after it has started the app");
        let kept = self.frame_kept_while_far_place_is_brought_in(state);
        self.drawn_frame_kept = kept.is_some();
        if let Some(kept) = kept {
            return kept;
        }
        self.bringing_in_far_place = false;
        let picture = self.bounced_picture(state);
        self.drawn_bounce = picture.bounce;
        let list_drag = self.list_drag_frame(request.time);
        let moved = list_dragging::moved_offsets(&list_drag);
        let contents = ViewportContents {
            selection: self.drawn_selection(),
            moved: &moved,
        };
        let (mut display_list, places, drawn_blocks) = self.view.as_ref().map_or_else(
            || (draw_paper(picture), Vec::new(), Vec::new()),
            |view| {
                let (display_list, places) =
                    draw_viewport_with_moved_blocks(view, &self.layouts, picture, contents);
                (display_list, places, view.blocks_in_viewport())
            },
        );
        self.drawn_blocks = drawn_blocks;
        self.drawn_paper_in_place_of_blocks = self.paper_in_place_of_blocks();
        self.note_list_drag_drawn(&list_drag, places);
        let underlines = self.composing_underlines(picture);
        draw_composing_underlines(&underlines, picture, &mut display_list);
        self.follow_drawn_blocks_with_input_text();
        self.drawn_scrolled_distance = self
            .view
            .as_ref()
            .map_or(0, NotebookView::scrolled_distance);
        let caret = self
            .caret_in_viewport()
            .filter(|_| !self.list_drag.dragging.moves_blocks());
        self.drawn_caret = caret.filter(|_| self.caret_blink.is_shown(request.time));
        if let Some(rect) = self.drawn_caret {
            draw_caret(rect, picture, &mut display_list);
        }
        self.draw_new_note_control(state, request.time, &mut display_list);
        self.draw_new_note_pull(state, &mut display_list);
        self.draw_toolbar(state, &mut display_list);
        self.wakes.caret_blink = caret.and_then(|_| self.caret_blink.next_change(request.time));
        let frame = Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
        };
        self.last_frame = Some(frame.clone());
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.text_input_started
            .then_some(self as &mut dyn TextInputDocument)
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.kind_of_hit(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.wakes.ask_for_the_earliest(&mut self.requests);
        requests.append(&mut self.requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.saved_window_place()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.library
            .wake_on_reply(ReplyWake::new(move || waker.wake()));
    }
}

fn scrolling_for(state: HostState, text_size: u16) -> ViewportScrolling {
    ViewportScrolling::new(state.abilities.scrolling, body_line_height(text_size))
}
