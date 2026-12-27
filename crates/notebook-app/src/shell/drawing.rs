use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{CoveredTop, HostState, HostTime};
use notebook_drawing::{
    DrawnViewport, NoteDateLayout, ViewportContents, ViewportPicture, draw_caret,
    draw_composing_underlines, draw_viewport_with_moved_blocks,
};
use notebook_editor::InterfaceModel;
use notebook_model::{BlockId, NoteId};
use notebook_view::{NotebookView, PlacedBlock};

use super::NotebookShell;
use super::list_dragging::block_moves;
use crate::caret_placing::NotesShift;
use crate::environment::paper;

const ADVANCE_FRAME: &str = "advance_frame";
const DRAW_NOTEBOOK_VIEW_WHEN_DUE: &str = "draw_notebook_view_when_due";

#[derive(Clone, Debug, Default)]
pub(super) struct NotebookViewDrawing {
    items: DisplayList,
    number: u64,
    due: bool,
    pub(super) note_dates: HashMap<NoteId, NoteDateLayout>,
}

impl NotebookViewDrawing {
    pub(super) const fn draw_for_warm_up(&mut self) {
        self.due = true;
    }

    pub(super) fn put_back_after_warm_up(&mut self, kept: Self) {
        self.due = kept.due;
        self.take(kept.items);
    }

    fn take(&mut self, items: DisplayList) {
        if items != self.items {
            self.items = items;
            self.number += 1;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct LastFrame {
    pub(super) blocks: Vec<PlacedBlock>,
    pub(super) blocks_drawn_again: Vec<BlockId>,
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

impl NotebookShell {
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

    /// The blocks whose drawing ran for the last frame, in the order they were drawn; the others in the viewport were
    /// drawn as their layouts kept them.
    #[must_use]
    pub fn blocks_drawn_again(&self) -> &[BlockId] {
        &self.last_frame.blocks_drawn_again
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

    /// The interface model: the selection, the typing format, composing text, whether the toolbar shows, the
    /// dragged list item, window focus and the rest of what `GLOSSARY.md` lists for it.
    ///
    /// The model is drawn but not shown whole, so this is how a test sees that drawing leaves it as it was.
    #[must_use]
    pub const fn interface_model(&self) -> &InterfaceModel {
        &self.model
    }

    pub(crate) fn advance_frame(&mut self, time: HostTime) {
        part_timing::time_step(ADVANCE_FRAME, || self.untimed_advance_frame(time));
    }

    fn untimed_advance_frame(&mut self, time: HostTime) {
        self.remember_selection_head_note();
        self.frame_time = time;
        self.spelling.note_frame_advanced();
        self.advance_to(time);
        self.notebook_view_drawing.due = true;
    }

    pub(crate) fn draw_notebook_view_when_due(&mut self) {
        part_timing::time_part(DRAW_NOTEBOOK_VIEW_WHEN_DUE, || {
            self.untimed_draw_notebook_view_when_due();
        });
    }

    fn untimed_draw_notebook_view_when_due(&mut self) {
        if !std::mem::take(&mut self.notebook_view_drawing.due) || self.drawn_frame_kept() {
            return;
        }
        let Some(state) = self.host_state.clone() else {
            return;
        };
        self.lay_out_note_dates();
        let mut drawn = DisplayList::new();
        self.draw_notebook_view(&state, &mut drawn);
        if self.notebook_view_out_of_sight(&state) {
            self.last_frame = LastFrame {
                scrolled_distance: self.last_frame.scrolled_distance,
                viewport_offset: self.last_frame.viewport_offset,
                shift: self.last_frame.shift,
                ..LastFrame::default()
            };
        }
        let place = self.notebook_view_place();
        let own = if place == Vector::new(0.0, 0.0) {
            drawn
        } else {
            drawn.moved_by(place.reversed())
        };
        self.notebook_view_drawing.take(own);
        self.ask_about_spelling_near_viewport();
    }

    fn notebook_view_out_of_sight(&self, state: &HostState) -> bool {
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        self.strip_places().is_some_and(|places| {
            places.middle.overlap(area).is_none() && !area.contains(places.middle.origin)
        })
    }

    pub(crate) const fn notebook_view_items(&self) -> &DisplayList {
        &self.notebook_view_drawing.items
    }

    pub(crate) const fn notebook_view_drawing_number(&self) -> u64 {
        self.notebook_view_drawing.number
    }

    pub(crate) fn notebook_view_place(&self) -> Vector {
        let strip_shift = self.notebook_view_strip_shift();
        Vector::new(strip_shift, -self.notebook_scroller_fraction())
    }

    fn notebook_view_strip_shift(&self) -> f32 {
        let Some(state) = &self.host_state else {
            return 0.0;
        };
        let strip_shift = self.strip_places().map_or(0, |_| {
            let own_column = crate::environment::TextColumn {
                left: 0.0,
                ..self.text_column(state)
            };
            self.bounced_picture(state).text_left - own_column.text_left()
        });
        geometry::pixels_from_whole(strip_shift)
    }

    pub(crate) fn notebook_scroller_fraction(&self) -> f32 {
        self.host_state
            .as_ref()
            .map_or(0.0, |state| self.scroller_fraction(state))
    }

    fn draw_notebook_view(&mut self, state: &HostState, display_list: &mut DisplayList) {
        let time = self.frame_time;
        let picture = self.bounced_picture(state);
        self.draw_note_dates(picture, display_list);
        let list_drag = &self.list_drag.frame;
        let moved = block_moves(list_drag);
        let misspelled = self.misspelled_words_to_draw();
        let contents = self.viewport_contents(&moved, &misspelled);
        let (drawn_viewport, blocks) = self
            .view
            .as_ref()
            .map(|view| {
                let drawn = draw_viewport_with_moved_blocks(view, &self.layouts, picture, contents);
                (drawn, view.blocks_in_viewport())
            })
            .unwrap_or_default();
        let DrawnViewport {
            display_list: drawn,
            places,
            drawn_again,
        } = drawn_viewport;
        let selection_rects = [&*display_list, &drawn]
            .into_iter()
            .flat_map(|drawn| filled_with(drawn, picture.theme.selection))
            .collect();
        let found_word_rects = filled_with(&drawn, picture.theme.found_word);
        let lifted_item = list_drag.lifted_item.and_then(|item| {
            places
                .iter()
                .find(|(block, _)| *block == item)
                .map(|(_, at)| *at)
        });
        let underlines = self.composing_underlines(picture);
        let caret = self
            .caret_to_draw()
            .filter(|_| self.caret_blink.is_shown(time));
        push_viewport_underlines_and_caret(display_list, drawn, &underlines, caret, picture);
        self.last_frame = LastFrame {
            blocks,
            blocks_drawn_again: drawn_again,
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
        };
        self.kept_frame.drawn(state.area);
    }

    fn viewport_contents<'a>(
        &'a self,
        moved: &'a [(BlockId, Vector)],
        misspelled: &'a [(BlockId, Vec<Range<usize>>)],
    ) -> ViewportContents<'a> {
        ViewportContents {
            selection: self.drawn_selection(),
            found_word: self.found_word_drawn(),
            misspelled,
            moved,
        }
    }

    pub(super) fn caret_to_draw(&self) -> Option<Rect> {
        self.caret_in_viewport().filter(|_| {
            !self.model.selection_ended()
                && self.model.window_focused()
                && self.model.notebook_view_focused()
                && !self.list_drag.dragging.moves_blocks()
                && !self.dialog_or_settings_pane_shows()
        })
    }

    pub(super) fn started_state(&self) -> Rc<HostState> {
        self.host_state
            .clone()
            .expect("a host draws a frame only after it has started the app")
    }
}

fn push_viewport_underlines_and_caret(
    display_list: &mut DisplayList,
    drawn: DisplayList,
    underlines: &[Rect],
    caret: Option<Rect>,
    picture: ViewportPicture,
) {
    display_list
        .make_room_for(drawn.items().len() + underlines.len() + usize::from(caret.is_some()));
    for item in drawn.into_items() {
        display_list.push(item);
    }
    draw_composing_underlines(underlines, picture, display_list);
    if let Some(rect) = caret {
        draw_caret(rect, picture, display_list);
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

/// The paper fading out down from the top of the app area where the host covers the top but for text, as an
/// iPhone's status bar does, over one and a half times the covered part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoveredTopFade {
    /// How far down it fades.
    pub depth: f32,
    /// The paper it fades from.
    pub paper: Colour,
}

impl CoveredTopFade {
    /// The fade under the covered top in `state`, or `None` where the host covers no top but for text.
    pub fn where_covered(state: &HostState) -> Option<Self> {
        let covered_top = state.area.covered.top;
        if state.abilities.covered_top != CoveredTop::TextOnly || covered_top <= 0.0 {
            return None;
        }
        Some(Self {
            depth: covered_top * FADE_DEPTH_IN_COVERED_TOPS,
            paper: paper(state),
        })
    }

    /// Draws it over the top of `size`.
    pub fn draw(self, size: Size, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRectFadingDown {
            rect: Rect::new(Point::default(), Size::new(size.width, self.depth)),
            colour: self.paper,
        });
    }
}
