use std::collections::HashMap;
use std::path::PathBuf;

use geometry::{Point, Rect, pixels_from_f64, whole_pixels_at_most, whole_pixels_covering};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, Lifecycle, PointerShape, ScrollEvent, ScrollReason, Scrolling,
    TextInputDocument,
};
use notebook_drawing::{
    BlockLayout, NoteContents, caret_rect_in_viewport, draw_caret, draw_paper, draw_viewport,
    estimated_note_height,
};
use notebook_editor::{CaretBlink, ViewportScrolling};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Selection, Time};
use notebook_store::{Direction, FingerprintedTextLayoutEnvironment, LaunchRequest, Storage};
use notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NotebookView, PlacedBlock};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::block_layouts::lay_out_loaded_blocks;
use crate::caret_placing::PlacingCaret;
use crate::environment::{body_line_height, picture, text_layout_environment};
use crate::settings::{
    NOTE_VIEW_MARGINS, SCREENS_KEPT_AROUND_VIEWPORT, SCREENS_LOADED_AROUND_VIEWPORT,
};
use crate::wakes::Wakes;

mod pointer;

/// Notebook, as an app any host can run.
///
/// It is given the storage thread and the path of the library file when it is made, and the time it launched,
/// since it reads no clock of its own. It reads at launch once the host has started and reported the app area's
/// size, and from then on reads more blocks whenever scrolling brings the viewport near the end of those loaded.
/// It waits for the replies to the reads it has sent, but never sends a read just to wait for it, at three
/// moments: when it draws a frame, when it handles a scroll, and when the app area changes size.
///
/// Once the notebook view opens it puts the caret at launch: at the end of the viewport anchor's block when no
/// anchor was saved, and otherwise at the start of the first block whose top is in the viewport. A primary press of
/// the mouse moves it. It draws the caret unless the host does, blinking while the window has the keyboard's focus.
#[derive(Debug)]
pub struct NotebookApp {
    library: OpenLibrary,
    fonts: Fonts,
    layout_fingerprint: [u8; 8],
    launch_time: Time,
    host_state: Option<HostState>,
    launch_environment: Option<TextLayoutEnvironment>,
    view: Option<NotebookView>,
    layouts: HashMap<BlockId, BlockLayout>,
    scrolling: ViewportScrolling,
    drawn_blocks: Vec<PlacedBlock>,
    scroller: Option<KnownScroller>,
    selection: Option<Selection>,
    caret_blink: CaretBlink,
    drawn_caret: Option<Rect>,
    pointer_shape: Option<PointerShape>,
    wakes: Wakes,
    requests: Vec<HostRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct KnownScroller {
    extent: u64,
    offset: f64,
    viewport_offset: u64,
}

impl KnownScroller {
    const fn of_view(view: &NotebookView, offset: f64) -> Self {
        Self {
            extent: view.notebook_height(),
            offset,
            viewport_offset: view.viewport_offset(),
        }
    }

    fn moved_with(self, view: &NotebookView) -> Self {
        let viewport_offset_change =
            whole_pixels_as_f64(view.viewport_offset()) - whole_pixels_as_f64(self.viewport_offset);
        Self::of_view(view, self.offset + viewport_offset_change)
    }
}

impl NotebookApp {
    /// An app that opens the library file at `library_path` through `storage`, launched at `launch_time`.
    ///
    /// It asks storage to open the file at once, without waiting, so the file opens while the host opens its window.
    #[must_use]
    pub fn new(storage: Storage, library_path: PathBuf, launch_time: Time) -> Self {
        let fonts = Fonts::bundled();
        let layout_fingerprint = fonts.layout_fingerprint();
        Self {
            library: OpenLibrary::open(storage, library_path),
            fonts,
            layout_fingerprint,
            launch_time,
            host_state: None,
            launch_environment: None,
            view: None,
            layouts: HashMap::new(),
            scrolling: ViewportScrolling::default(),
            drawn_blocks: Vec::new(),
            scroller: None,
            selection: None,
            caret_blink: CaretBlink::new(None),
            drawn_caret: None,
            pointer_shape: None,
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

    /// The selection, or `None` until the notebook view opens with a block to put the caret in.
    ///
    /// A frame shows a caret as a fill, so this is how a script sees which text position it is at.
    #[must_use]
    pub const fn selection(&self) -> Option<Selection> {
        self.selection
    }

    /// The caret's rectangle in the last frame, in the app area, or `None` when it drew no caret.
    ///
    /// A frame holds the caret as one fill among many, so this is how a script sees where it was drawn.
    #[must_use]
    pub const fn drawn_caret(&self) -> Option<Rect> {
        self.drawn_caret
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

    fn owns_scroller(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.scrolling == Scrolling::HostScroller)
    }

    fn tell_scroller(&mut self) {
        let Some(view) = self.view.as_ref().filter(|_| self.owns_scroller()) else {
            return;
        };
        let (place, reason) = self.scroller.map_or_else(
            || {
                let offset = whole_pixels_as_f64(view.viewport_offset());
                (KnownScroller::of_view(view, offset), ScrollReason::Jump)
            },
            |known| (known.moved_with(view), ScrollReason::KeepAnchor),
        );
        if self.scroller.replace(place) == Some(place) {
            return;
        }
        self.requests.push(HostRequest::SetScroller {
            extent: whole_pixels_as_f64(place.extent),
            offset: place.offset,
            reason,
        });
    }

    fn follow_scroller(&mut self, offset: f64) {
        self.bring_view_up_to_date();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let viewport_offset_before = view.viewport_offset();
        let offset_in_whole_pixels =
            u64::try_from(whole_pixels_at_most(pixels_from_f64(offset))).unwrap_or(0);
        view.scroll_to(offset_in_whole_pixels);
        self.scroller = Some(KnownScroller::of_view(view, offset));
        if view.viewport_offset() != viewport_offset_before {
            self.requests.push(HostRequest::Frame);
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
        }
    }

    fn placing_caret(&self) -> Option<PlacingCaret<'_>> {
        Some(PlacingCaret {
            view: self.view.as_ref()?,
            layouts: &self.layouts,
            library: &self.library,
            text_left: picture(self.host_state?).text_left,
        })
    }

    fn app_draws_caret(&self) -> bool {
        self.host_state
            .is_some_and(|state| !state.abilities.draws_caret)
    }

    fn caret_in_viewport(&self) -> Option<Rect> {
        let caret = self.selection?.caret_position()?;
        let view = self.view.as_ref().filter(|_| self.app_draws_caret())?;
        caret_rect_in_viewport(view, &self.layouts, caret, picture(self.host_state?))
    }

    fn set_window_focus(&mut self, focused: bool, time: HostTime) {
        self.caret_blink.set_window_focused(focused, time);
        self.requests.push(HostRequest::Frame);
    }

    fn wake(&mut self, time: HostTime) -> EventOutcome {
        self.wakes.woken();
        let momentum = self.scrolling.has_momentum();
        if momentum || self.wakes.caret_blink_is_due(time) {
            self.requests.push(HostRequest::Frame);
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn open_view(
        &self,
        environment: TextLayoutEnvironment,
        run: LaidOutRun,
    ) -> Option<NotebookView> {
        let notebook = self.library.notebook()?;
        let saved_heights_hold = self.launch_environment == Some(environment);
        let notes = notebook
            .notes
            .iter()
            .map(|summary| NoteEntry {
                id: summary.id,
                block_count: summary.block_count,
                exact_height: summary.height.filter(|_| saved_heights_hold),
                estimated_height: estimated_note_height(
                    NoteContents {
                        block_count: summary.block_count,
                        text_bytes: summary.text_bytes,
                        large_heading_count: summary.large_heading_count,
                        small_heading_count: summary.small_heading_count,
                    },
                    environment,
                ),
            })
            .collect();
        let mut view = NotebookView::new(notes, NOTE_VIEW_MARGINS, self.viewport_height());
        view.set_laid_out_run(run);
        match notebook
            .anchor
            .and_then(|anchor| Some((anchor.block, anchor.distance_below_viewport_top?)))
        {
            Some((block, distance)) => view.set_viewport_anchor(notebook_view::ViewportAnchor {
                block,
                distance_below_viewport_top: i64::from(distance),
            }),
            None => view.scroll_to_end(),
        }
        Some(view)
    }

    fn laid_out_run(&self) -> LaidOutRun {
        let blocks = self
            .library
            .loaded_blocks()
            .iter()
            .filter_map(|note_block| {
                let block = note_block.block.id();
                Some(LaidOutBlock {
                    note: note_block.note,
                    block,
                    height: self.layouts.get(&block)?.height(),
                })
            })
            .collect();
        LaidOutRun {
            blocks,
            reaches_start: self.library.reaches_start(),
            reaches_end: self.library.reaches_end(),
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
        let far_blocks: Vec<BlockId> = placed[..far_above]
            .iter()
            .chain(&placed[placed.len() - far_below..])
            .map(|block| block.block)
            .collect();
        if far_blocks.is_empty() {
            return;
        }
        self.library.unload(Direction::Backward, far_above);
        self.library.unload(Direction::Forward, far_below);
        for block in far_blocks {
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
        match event.kind {
            HostEventKind::Started(state) => self.start(state),
            HostEventKind::StateChanged(state) => self.change_state(state),
            HostEventKind::Scroll(scroll) => self.scroll(scroll, event.time),
            HostEventKind::Wake => return self.wake(event.time),
            HostEventKind::WindowFocus(focused) => self.set_window_focus(focused, event.time),
            HostEventKind::Pointer(pointer) => return self.handle_pointer(pointer, event.time),
            HostEventKind::ScrollerMoved { offset, .. } if self.owns_scroller() => {
                self.follow_scroller(offset);
            }
            HostEventKind::Lifecycle(Lifecycle::Foreground) => {
                self.requests.push(HostRequest::Frame);
            }
            HostEventKind::Lifecycle(Lifecycle::CloseRequested) => {
                self.requests.push(HostRequest::Close);
            }
            _ => return EventOutcome::Ignored,
        }
        EventOutcome::Handled
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.follow_momentum(request.time);
        self.load_around_viewport();
        self.tell_scroller();
        let state = self
            .host_state
            .expect("a host draws a frame only after it has started the app");
        let picture = picture(state);
        let (mut display_list, drawn_blocks) = self.view.as_ref().map_or_else(
            || (draw_paper(picture), Vec::new()),
            |view| {
                (
                    draw_viewport(view, &self.layouts, picture),
                    view.blocks_in_viewport(),
                )
            },
        );
        self.drawn_blocks = drawn_blocks;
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
        None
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

fn whole_pixels_as_f64(pixels: u64) -> f64 {
    f64::from(u32::try_from(pixels).unwrap_or(u32::MAX))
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
