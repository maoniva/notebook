use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{CoveredTop, Frame, FrameRequest, HostState, HostTime};
use notebook_drawing::{
    ViewportContents, ViewportPicture, draw_caret, draw_composing_underlines, draw_paper,
    draw_viewport_with_moved_blocks,
};
use notebook_editor::InterfaceModel;
use notebook_model::BlockId;
use notebook_view::{NotebookView, PlacedBlock};

use super::NotebookApp;
use super::list_dragging::block_moves;
use crate::caret_placing::NotesShift;

#[derive(Clone, Debug, Default)]
pub(super) struct LastFrame {
    pub(super) blocks: Vec<PlacedBlock>,
    pub(super) paper_in_place_of_blocks: u32,
    pub(super) scrolled_distance: i64,
    pub(super) viewport_offset: u64,
    pub(super) shift: NotesShift,
    pub(super) caret: Option<Rect>,
    pub(super) selection_rects: Vec<Rect>,
    pub(super) found_word_rects: Vec<Rect>,
    pub(super) blocks_at: Vec<(BlockId, Point)>,
    pub(super) lifted_item: Option<Point>,
}

pub(super) enum Drawing {
    Kept(Frame),
    Drawn { frame: Frame, last_frame: LastFrame },
}

impl NotebookApp {
    /// How far scrolling had moved the viewport through the notebook when the last frame was drawn, towards the end
    /// when positive, as [`NotebookView::scrolled_distance`] counts it.
    ///
    /// Keeping the viewport anchor changes the viewport offset without moving what is on screen, so this is how a
    /// script tells a scroll from drift between two frames.
    #[must_use]
    pub const fn drawn_scrolled_distance(&self) -> i64 {
        self.last_frame.scrolled_distance
    }

    /// The viewport offset when the last frame was drawn, or 0 when it was drawn with no notebook view.
    ///
    /// A frame kept while a far place is brought in shows the viewport where it was, so this is how a script finds
    /// the block tops a frame drew from where it drew the blocks.
    #[must_use]
    pub const fn drawn_viewport_offset(&self) -> u64 {
        self.last_frame.viewport_offset
    }

    /// Where the text of `block` sits from the block's top left corner: right by its indent and list marker, down by
    /// the space above it; `None` when the block is not laid out.
    ///
    /// A frame draws a block's glyphs from that point, so this is how a script finds a block's top from its glyphs.
    #[must_use]
    pub fn block_text_offset(&self, block: BlockId) -> Option<Point> {
        let layout = self.layouts.get(&block)?;
        Some(Point::new(
            f32::from(layout.text_left()),
            f32::from(layout.text_top()),
        ))
    }

    /// The frame for `request` drawn from the app as it is, which changes nothing; the host's `draw_frame` first
    /// advances what moves with time, such as momentum, to the request's time.
    ///
    /// A host only ever draws after advancing, so this is how a test sees that drawing only reads.
    #[must_use]
    pub fn draw(&self, request: FrameRequest) -> Frame {
        match self.drawing(request.time) {
            Drawing::Kept(frame) | Drawing::Drawn { frame, .. } => frame,
        }
    }

    /// The interface model: the selection, the typing format, composing text, whether the toolbar shows, the
    /// dragged list item, the text size and window focus.
    ///
    /// The model is drawn but not shown whole, so this is how a test sees that drawing leaves it as it was.
    #[must_use]
    pub const fn interface_model(&self) -> &InterfaceModel {
        &self.model
    }

    pub(super) fn draw_frame_for(&mut self, request: FrameRequest) -> Frame {
        self.advance_to(request.time);
        match self.drawing(request.time) {
            Drawing::Kept(frame) => frame,
            Drawing::Drawn { frame, last_frame } => {
                self.last_frame = last_frame;
                self.kept_frame.drawn(frame)
            }
        }
    }

    fn drawing(&self, time: HostTime) -> Drawing {
        let state = self.started_state();
        if let Some(kept) = self.kept_frame.kept() {
            return Drawing::Kept(kept.clone());
        }
        let picture = self.bounced_picture(state);
        let list_drag = &self.list_drag.frame;
        let moved = block_moves(list_drag);
        let contents = self.viewport_contents(&moved);
        let (mut display_list, places, blocks) = self.view.as_ref().map_or_else(
            || (draw_paper(picture), Vec::new(), Vec::new()),
            |view| {
                let (display_list, places) =
                    draw_viewport_with_moved_blocks(view, &self.layouts, picture, contents);
                (display_list, places, view.blocks_in_viewport())
            },
        );
        let selection_rects = filled_with(&display_list, picture.theme.selection);
        let found_word_rects = filled_with(&display_list, picture.theme.found_word);
        let lifted_item = list_drag.lifted_item.and_then(|item| {
            places
                .iter()
                .find(|(block, _)| *block == item)
                .map(|(_, at)| *at)
        });
        let underlines = self.composing_underlines(picture);
        draw_composing_underlines(&underlines, picture, &mut display_list);
        let caret = self
            .caret_to_draw()
            .filter(|_| self.caret_blink.is_shown(time));
        if let Some(rect) = caret {
            draw_caret(rect, picture, &mut display_list);
        }
        self.draw_new_note_control(state, time, &mut display_list);
        self.draw_new_note_pull(&mut display_list);
        let over_selection = self.draw_over_notes(state, (picture, time), &mut display_list);
        Drawing::Drawn {
            frame: Frame {
                size: state.area.size,
                scale: state.area.scale,
                display_list,
                paste_control: self.drawn_paste_control(picture.theme.paper),
                over_selection,
            },
            last_frame: LastFrame {
                blocks,
                paper_in_place_of_blocks: self.paper_in_place_of_blocks(),
                scrolled_distance: self
                    .view
                    .as_ref()
                    .map_or(0, NotebookView::scrolled_distance),
                viewport_offset: self.view.as_ref().map_or(0, NotebookView::viewport_offset),
                shift: NotesShift::of(picture),
                caret,
                selection_rects,
                found_word_rects,
                blocks_at: places,
                lifted_item,
            },
        }
    }

    fn viewport_contents<'a>(&'a self, moved: &'a [(BlockId, Vector)]) -> ViewportContents<'a> {
        ViewportContents {
            selection: self.drawn_selection(),
            found_word: self.found_word_drawn(),
            moved,
        }
    }

    fn draw_over_notes(
        &self,
        state: HostState,
        (picture, time): (ViewportPicture, HostTime),
        display_list: &mut DisplayList,
    ) -> DisplayList {
        let mut over_selection = DisplayList::new();
        let over_notes = if state.abilities.draws_selection {
            &mut over_selection
        } else {
            display_list
        };
        self.draw_strip_bottom_fade(picture.theme.paper, over_notes);
        self.draw_sidebars(picture.theme.paper, over_notes);
        self.draw_toolbar(over_notes);
        if self.keyboard_focus.shows() && !self.dialog_shows() {
            let theme = super::toolbar::theme_for(state);
            let controls = interface_kit::DescribesControls::control_descriptions(self);
            self.keyboard_focus.draw(&controls, &theme, over_notes);
        }
        self.draw_open_menu(time, over_notes);
        self.draw_dialog(time, over_notes);
        draw_fade_under_covered_top(state, picture, over_notes);
        over_selection
    }

    pub(super) fn caret_to_draw(&self) -> Option<Rect> {
        self.caret_in_viewport().filter(|_| {
            self.model.window_focused()
                && self.model.notebook_view_focused()
                && !self.list_drag.dragging.moves_blocks()
                && !self.dialog_shows()
        })
    }

    pub(super) const fn started_state(&self) -> HostState {
        self.host_state
            .expect("a host draws a frame only after it has started the app")
    }
}

fn filled_with(display_list: &DisplayList, colour: Colour) -> Vec<Rect> {
    display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::FillRect {
                rect,
                colour: filled,
            } if *filled == colour => Some(*rect),
            _ => None,
        })
        .collect()
}

const FADE_DEPTH_IN_COVERED_TOPS: f32 = 1.5;

fn draw_fade_under_covered_top(
    state: HostState,
    picture: ViewportPicture,
    display_list: &mut DisplayList,
) {
    let covered_top = state.area.covered.top;
    if state.abilities.covered_top != CoveredTop::TextOnly || covered_top <= 0.0 {
        return;
    }
    display_list.push(DisplayItem::FillRectFadingDown {
        rect: Rect::new(
            Point::default(),
            Size::new(picture.area.width, covered_top * FADE_DEPTH_IN_COVERED_TOPS),
        ),
        colour: picture.theme.paper,
    });
}
