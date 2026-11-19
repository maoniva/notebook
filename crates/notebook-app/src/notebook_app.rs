use std::collections::HashMap;
use std::path::PathBuf;

use geometry::{
    Point, pixels_from_whole, whole_pixels_at_most, whole_pixels_covering, whole_pixels_toward_zero,
};
use host_contract::{
    App, Appearance, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, Lifecycle, ScrollDelta, ScrollEvent, TextInputDocument,
};
use notebook_drawing::{
    BlockLayout, Theme, ViewportPicture, draw_viewport, estimated_note_height, lay_out_block,
};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, Time};
use notebook_store::{Direction, FingerprintedTextLayoutEnvironment, LaunchRequest, Storage};
use notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NotebookView, PlacedBlock};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::settings::{
    LONGEST_TEXT_WIDTH, NOTE_VIEW_MARGINS, SCREENS_KEPT_AROUND_VIEWPORT,
    SCREENS_LOADED_AROUND_VIEWPORT, SCROLL_LINE_IN_TEXT_LINES, SIDE_MARGIN, TEXT_SIZE,
};

/// Notebook, as an app any host can run.
///
/// It is given the storage thread and the path of the library file when it is made, and the time it launched,
/// since it reads no clock of its own. It reads at launch once the host has started and reported the app area's
/// size, and from then on reads more blocks whenever scrolling brings the viewport near the end of those loaded.
/// It waits for the replies to the reads it has sent, but never sends a read just to wait for it, at three
/// moments: when it draws a frame, when it handles a scroll, and when the app area changes size.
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
    scroll_remainder: f32,
    drawn_blocks: Vec<PlacedBlock>,
    requests: Vec<HostRequest>,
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
            scroll_remainder: 0.0,
            drawn_blocks: Vec::new(),
            requests: Vec::new(),
        }
    }

    /// The viewport offset, once the notebook is open.
    #[must_use]
    pub fn viewport_offset(&self) -> Option<u64> {
        self.view.as_ref().map(NotebookView::viewport_offset)
    }

    /// The blocks loaded from storage, in notebook order.
    #[must_use]
    pub fn loaded_blocks(&self) -> Vec<BlockId> {
        self.library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect()
    }

    /// The blocks the last frame drew, in notebook order, with their block tops.
    #[must_use]
    pub fn drawn_blocks(&self) -> &[PlacedBlock] {
        &self.drawn_blocks
    }

    fn start(&mut self, state: HostState) {
        self.host_state = Some(state);
        let environment = text_layout_environment(state);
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

    fn scroll(&mut self, scroll: ScrollEvent) {
        self.bring_view_up_to_date();
        let line_height = self
            .host_state
            .map_or(0, |state| text_layout_environment(state).line_height());
        let pixels = match scroll.delta {
            ScrollDelta::Lines(lines) => {
                lines.y * f32::from(line_height) * f32::from(SCROLL_LINE_IN_TEXT_LINES)
            }
            ScrollDelta::Pixels(pixels) => pixels.y,
        };
        self.scroll_remainder += pixels;
        let whole = whole_pixels_toward_zero(self.scroll_remainder);
        self.scroll_remainder -= pixels_from_whole(whole);
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let offset_before = view.viewport_offset();
        view.scroll_by(i64::from(whole));
        if view.viewport_offset() != offset_before {
            self.requests.push(HostRequest::Frame);
        }
    }

    fn bring_view_up_to_date(&mut self) {
        self.library.wait_for_replies();
        let Some(state) = self.host_state else {
            return;
        };
        let environment = text_layout_environment(state);
        let fonts = &mut self.fonts;
        for note_block in self.library.loaded_blocks() {
            self.layouts
                .entry(note_block.block.id())
                .or_insert_with(|| lay_out_block(fonts, &note_block.block, environment));
        }
        let run = self.laid_out_run();
        if let Some(view) = self.view.as_mut() {
            view.set_laid_out_run(run);
        } else {
            self.view = self.open_view(environment, run);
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
                    summary.block_count,
                    summary.text_bytes,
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
        let line_height = self
            .host_state
            .map_or(1, |state| text_layout_environment(state).line_height());
        self.viewport_height()
            .div_ceil(u32::from(line_height.max(1)))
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
            HostEventKind::Scroll(scroll) => self.scroll(scroll),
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

    fn draw_frame(&mut self, _request: FrameRequest) -> Frame {
        self.load_around_viewport();
        let state = self
            .host_state
            .expect("a host draws a frame only after it has started the app");
        let picture = picture(state);
        let (display_list, drawn_blocks) = self.view.as_ref().map_or_else(
            || (draw_viewport_of_nothing(picture), Vec::new()),
            |view| {
                (
                    draw_viewport(view, &self.layouts, picture),
                    view.blocks_in_viewport(),
                )
            },
        );
        self.drawn_blocks = drawn_blocks;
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
            let viewport_offset = self.viewport_offset().unwrap_or(0);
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
        requests.append(&mut self.requests);
    }
}

fn draw_viewport_of_nothing(picture: ViewportPicture) -> drawing::DisplayList {
    let mut display_list = drawing::DisplayList::new();
    display_list.push(drawing::DisplayItem::FillRect {
        rect: geometry::Rect::new(Point::default(), picture.area),
        colour: picture.theme.paper,
    });
    display_list
}

fn text_layout_environment(state: HostState) -> TextLayoutEnvironment {
    let area_width = u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0);
    TextLayoutEnvironment {
        text_width: area_width
            .saturating_sub(SIDE_MARGIN * 2)
            .clamp(1, LONGEST_TEXT_WIDTH),
        text_size: TEXT_SIZE,
    }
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

fn picture(state: HostState) -> ViewportPicture {
    let text_width = text_layout_environment(state).text_width;
    let area_width = u16::try_from(whole_pixels_at_most(state.area.size.width)).unwrap_or(0);
    ViewportPicture {
        area: state.area.size,
        text_left: area_width.saturating_sub(text_width) / 2,
        text_width,
        theme: match state.preferences.appearance {
            Appearance::Light => Theme::LIGHT,
            Appearance::Dark => Theme::DARK,
        },
    }
}
