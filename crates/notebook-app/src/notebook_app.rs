use std::collections::HashMap;
use std::path::PathBuf;

use geometry::{Point, Rect, whole_pixels_at_most, whole_pixels_covering};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, Lifecycle, PointerShape, ScrollEvent, ScrollReason, TextInputDocument,
};
use notebook_drawing::{
    BlockLayout, composing_underlines, draw_caret, draw_composing_underlines, draw_paper,
    draw_viewport,
};
use notebook_editor::{CaretBlink, ClickCounting, ViewportScrolling};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Selection, Time};
use notebook_store::{Direction, FingerprintedTextLayoutEnvironment, LaunchRequest, Storage};
use notebook_view::{NotebookView, PlacedBlock};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::block_layouts::lay_out_loaded_blocks;
use crate::environment::{body_line_height, text_layout_environment};
use crate::new_ids::NewIds;
use crate::settings::{SCREENS_KEPT_AROUND_VIEWPORT, SCREENS_LOADED_AROUND_VIEWPORT};
use crate::wakes::Wakes;

mod caret;
mod editing;
mod far_places;
mod formatting;
mod keys;
mod pointer;
mod saving;
mod scroller;
mod selecting;
mod text_input;
mod undoing;
mod view;

use formatting::HeldTypingFormat;
use scroller::KnownScroller;
use selecting::PointerSelecting;
use text_input::{InputStretch, OpenComposition};

/// Notebook, as an app any host can run.
///
/// It is given the storage thread and the path of the library file when it is made, the time it launched and a random
/// seed, since it reads no clock and makes no random numbers of its own: a block an edit makes takes its id from the
/// launch time plus the host's time since it started, and from numbers made from the seed. It reads at launch once the host has started and reported the app area's
/// size, and from then on reads more blocks whenever scrolling brings the viewport near the end of those loaded.
/// It waits for the replies to its reads when it draws a frame, handles a scroll or the app area changes size, and
/// right after sending one only when a key needs blocks that are not loaded.
///
/// Once the notebook view opens it puts the caret at launch: at the end of the viewport anchor's block when no
/// anchor was saved, and otherwise at the start of the first block whose top is in the viewport. A primary press of
/// the mouse moves it, and so do the keys and text commands that name the actions that move the caret or extend the
/// selection, after which the viewport moves as little as it must to show the selection head. The keys for the
/// start and the end of the notebook load the blocks there in place of those loaded and jump the viewport to them,
/// and Select All loads the note the caret is in and selects all of it. Dragging selects, a double or triple click
/// selects a word or a block, Shift with a press extends the selection, and dragging past the viewport scrolls
/// toward the pointer. It draws the caret unless the host does, blinking while the window has the keyboard's focus,
/// and the selection unless the host does.
///
/// Once the caret is placed it starts text input, and is its own text input document: the platform's typing replaces
/// the selection through it, and the keys and text commands that split a block and delete edit the blocks too. Each
/// edit is planned into a patch, applied to the open library, and the changed blocks are laid out again. The library
/// records it as an undo step, and Undo and Redo apply a step's patches the same way, reading its note first when its
/// blocks are not loaded and moving the viewport just far enough to show the selection they put back. A format action
/// sets or clears its format over the selection as one undo step, and at a caret changes the typing format, which
/// lasts while typing moves the caret and ends when anything else moves it.
///
/// The open library saves the unsaved blocks 800 ms after the last edit, through a wake it asks the host for, and
/// at once when the app leaves the screen; when the person asks to close the window it saves and asks the host to
/// close once storage has answered. A save carries the exact note heights and the viewport anchor, and the app
/// waits for its answer; one storage refuses is tried again 5 s later.
///
/// An input method's composing text is drawn in its block, underlined, but goes into the block only when the
/// composition ends, as one edit and one undo step; a press or a key the app acts on ends the composition first.
#[derive(Debug)]
pub struct NotebookApp {
    library: OpenLibrary,
    fonts: Fonts,
    layout_fingerprint: [u8; 8],
    launch_time: Time,
    new_ids: NewIds,
    last_event_time: HostTime,
    host_state: Option<HostState>,
    launch_environment: Option<TextLayoutEnvironment>,
    view: Option<NotebookView>,
    layouts: HashMap<BlockId, BlockLayout>,
    scrolling: ViewportScrolling,
    drawn_blocks: Vec<PlacedBlock>,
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
    composition: Option<OpenComposition>,
    input_viewport_place: Option<(u64, i32)>,
    wakes: Wakes,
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
            launch_environment: None,
            view: None,
            layouts: HashMap::new(),
            scrolling: ViewportScrolling::default(),
            drawn_blocks: Vec::new(),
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
            composition: None,
            input_viewport_place: None,
            wakes: Wakes::default(),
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
        let environment = text_layout_environment(state);
        self.scrolling = scrolling_for(state);
        self.launch_environment = Some(environment);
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
        if before.map(scrolling_for) != Some(scrolling_for(state)) {
            self.scrolling = scrolling_for(state);
        }
        if before.map(|before| before.area.size) != Some(state.area.size) {
            let anchor = self.view.as_ref().and_then(NotebookView::viewport_anchor);
            self.view = None;
            self.layouts.clear();
            self.bring_view_up_to_date();
            if let (Some(view), Some(anchor)) = (self.view.as_mut(), anchor) {
                view.set_viewport_anchor(anchor);
            }
        }
        self.requests.push(HostRequest::Frame);
    }

    fn scroll(&mut self, scroll: ScrollEvent, time: HostTime) {
        self.bring_view_up_to_date();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        if self.scrolling.scroll(view, scroll, time) {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn follow_momentum(&mut self, time: HostTime) {
        self.bring_view_up_to_date();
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

    fn bring_view_up_to_date(&mut self) {
        self.library.wait_for_replies();
        let Some(state) = self.host_state else {
            return;
        };
        let environment = text_layout_environment(state);
        lay_out_loaded_blocks(
            &mut self.fonts,
            &mut self.layouts,
            self.library.loaded_blocks(),
            environment,
        );
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run(run);
        } else {
            self.view = self.open_view(environment, run);
        }
        if self.selection.is_none() {
            self.selection = self
                .placing_caret()
                .and_then(|placing| placing.caret_at_launch())
                .map(Selection::caret);
            self.start_text_input();
        }
    }

    fn load_around_viewport(&mut self) {
        loop {
            self.bring_view_up_to_date();
            let Some(view) = self.view.as_ref() else {
                return;
            };
            let wanted = u64::from(view.viewport_height()) * SCREENS_LOADED_AROUND_VIEWPORT;
            let (above, below) = laid_out_reach(view);
            let blocks_per_screen = self.blocks_per_screen();
            if above < wanted {
                self.library
                    .read_more(Direction::Backward, blocks_per_screen);
            }
            if below < wanted {
                self.library
                    .read_more(Direction::Forward, blocks_per_screen);
            }
            if !self.library.is_waiting() {
                break;
            }
        }
        self.let_go_of_far_blocks();
    }

    fn let_go_of_far_blocks(&mut self) {
        let Some(view) = self.view.as_ref() else {
            return;
        };
        let kept = u64::from(view.viewport_height()) * SCREENS_KEPT_AROUND_VIEWPORT;
        let keep_from = view.viewport_offset().saturating_sub(kept);
        let keep_to = view.viewport_bottom() + kept;
        let placed = view.laid_out_blocks();
        let far_above = placed
            .iter()
            .take_while(|block| block.block_top + u64::from(block.height) <= keep_from)
            .count();
        let far_below = placed
            .iter()
            .rev()
            .take_while(|block| block.block_top >= keep_to)
            .count();
        if far_above + far_below == 0 {
            return;
        }
        let blocks: Vec<BlockId> = placed.iter().map(|block| block.block).collect();
        let dropped_above = self
            .library
            .unload(Direction::Backward, far_above, self.selection);
        let dropped_below = self
            .library
            .unload(Direction::Forward, far_below, self.selection);
        let far_blocks = blocks[..dropped_above]
            .iter()
            .chain(&blocks[blocks.len() - dropped_below..]);
        for &block in far_blocks {
            self.layouts.remove(&block);
        }
        self.bring_view_up_to_date();
    }

    fn viewport_height(&self) -> u32 {
        self.host_state
            .map_or(0, |state| whole_pixels_covering(state.area.size.height))
    }

    fn blocks_per_screen(&self) -> u32 {
        self.viewport_height()
            .div_ceil(u32::from(body_line_height().max(1)))
            + 1
    }

    fn storage_environment(
        &self,
        environment: TextLayoutEnvironment,
    ) -> FingerprintedTextLayoutEnvironment {
        FingerprintedTextLayoutEnvironment {
            text_width: u32::from(environment.text_width),
            text_size: u32::from(environment.text_size),
            layout_fingerprint: self.layout_fingerprint,
        }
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
            HostEventKind::WindowFocus(focused) => self.set_window_focus(focused, event.time),
            HostEventKind::Pointer(pointer) => return self.handle_pointer(pointer, event.time),
            HostEventKind::Key(ref key) => return self.handle_key(key, event.time),
            HostEventKind::TextCommand(command) => {
                return self.handle_text_command(command, event.time);
            }
            HostEventKind::ScrollerMoved { offset, .. } if self.owns_scroller() => {
                self.follow_scroller(offset);
            }
            HostEventKind::Lifecycle(Lifecycle::Foreground) => {
                self.requests.push(HostRequest::Frame);
            }
            HostEventKind::Lifecycle(Lifecycle::Background) => {
                self.end_composition_for_own_change();
                self.save(event.time);
            }
            HostEventKind::Lifecycle(Lifecycle::CloseRequested) => {
                self.end_composition_for_own_change();
                self.save_and_close(event.time);
            }
            _ => return EventOutcome::Ignored,
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.follow_momentum(request.time);
        self.scroll_while_selecting(request.time);
        self.load_around_viewport();
        let _ = self.follow_pointer_with_selection_head();
        self.keep_scrolling_while_selecting();
        self.tell_scroller();
        let state = self
            .host_state
            .expect("a host draws a frame only after it has started the app");
        let picture = self.bounced_picture(state);
        self.drawn_bounce = picture.bounce;
        let (mut display_list, drawn_blocks) = self.view.as_ref().map_or_else(
            || (draw_paper(picture), Vec::new()),
            |view| {
                (
                    draw_viewport(view, &self.layouts, picture, self.drawn_selection()),
                    view.blocks_in_viewport(),
                )
            },
        );
        self.drawn_blocks = drawn_blocks;
        if let (Some(composing), Some(view)) = (self.shown_composing_text(), self.view.as_ref()) {
            let underlines = composing_underlines(view, &self.layouts, &composing, picture);
            draw_composing_underlines(&underlines, picture, &mut display_list);
        }
        self.follow_drawn_blocks_with_input_text();
        self.drawn_scrolled_distance = self
            .view
            .as_ref()
            .map_or(0, NotebookView::scrolled_distance);
        let caret = self.caret_in_viewport();
        self.drawn_caret = caret.filter(|_| self.caret_blink.is_shown(request.time));
        if let Some(rect) = self.drawn_caret {
            draw_caret(rect, picture, &mut display_list);
        }
        self.wakes.caret_blink = caret.and_then(|_| self.caret_blink.next_change(request.time));
        Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.text_input_started
            .then_some(self as &mut dyn TextInputDocument)
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        let over_a_block = self.drawn_blocks.iter().any(|placed| {
            let viewport_offset = self.view.as_ref().map_or(0, NotebookView::viewport_offset);
            let top = placed.block_top.saturating_sub(viewport_offset);
            let bottom =
                (placed.block_top + u64::from(placed.height)).saturating_sub(viewport_offset);
            let y = u64::try_from(whole_pixels_at_most(point.y)).unwrap_or(0);
            (top..bottom).contains(&y)
        });
        if over_a_block {
            HitKind::Text
        } else {
            HitKind::Background
        }
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.wakes.ask_for_the_earliest(&mut self.requests);
        requests.append(&mut self.requests);
    }
}

fn scrolling_for(state: HostState) -> ViewportScrolling {
    ViewportScrolling::new(state.abilities.scrolling, body_line_height())
}

fn laid_out_reach(view: &NotebookView) -> (u64, u64) {
    let placed = view.laid_out_blocks();
    let above = placed.first().map_or(0, |first| {
        view.viewport_offset().saturating_sub(first.block_top)
    });
    let below = placed.last().map_or(0, |last| {
        (last.block_top + u64::from(last.height)).saturating_sub(view.viewport_bottom())
    });
    (above, below)
}
