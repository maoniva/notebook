use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector, pixels_from_whole};
use host_contract::{CoveredTop, HostState, HostTime};
use interface_kit::LayersOff;
use notebook_drawing::{
    DrawnNotes, DrawnPart, DrawnPartKind, DrawnStretch, NoteDateLayout, ViewportContents,
    ViewportPicture, caret_rect_where_laid_out, draw_caret, draw_composing_underlines,
    draw_notes_in, drawn_stretch_of, drawn_stretch_of_block,
};
use notebook_editor::InterfaceModel;
use notebook_model::{BlockId, NoteId};
use notebook_view::{NotebookView, PlacedBlock};

use super::NotebookShell;
use super::list_dragging::block_moves;
use super::notebook_view_content::{NotebookViewContent, PartsOfFrame};
use crate::caret_placing::NotesShift;
use crate::environment::paper;

const ADVANCE_FRAME: &str = "advance_frame";
const DRAW_NOTEBOOK_VIEW_WHEN_DUE: &str = "draw_notebook_view_when_due";

#[derive(Clone, Debug, Default)]
pub(super) struct NotebookViewDrawing {
    pub(super) content: NotebookViewContent,
    due: bool,
    pub(super) layers_off: LayersOff,
    pub(super) note_dates: HashMap<NoteId, NoteDateLayout>,
}

impl NotebookViewDrawing {
    pub(super) const fn draw_for_warm_up(&mut self) {
        self.due = true;
    }

    pub(super) fn put_back_after_warm_up(&mut self, kept: Self) {
        self.due = kept.due;
        self.content.put_back_after_warm_up(kept.content);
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
        self.keep_content_origin_near();
        let stretch = self.choose_stretch_to_draw();
        self.lay_out_note_dates(&stretch);
        let drawn = self.draw_notebook_view(&state, &stretch);
        if self.notebook_view_out_of_sight(&state) {
            self.last_frame = LastFrame {
                scrolled_distance: self.last_frame.scrolled_distance,
                viewport_offset: self.last_frame.viewport_offset,
                shift: self.last_frame.shift,
                ..LastFrame::default()
            };
        }
        self.notebook_view_drawing.content.take(drawn);
        self.ask_about_spelling_near_viewport();
    }

    fn keep_content_origin_near(&mut self) {
        let scrolled_distance = self.scrolled_distance_now();
        self.notebook_view_drawing
            .content
            .keep_origin_near(scrolled_distance);
    }

    fn scrolled_distance_now(&self) -> i64 {
        self.view
            .as_ref()
            .map_or(0, NotebookView::scrolled_distance)
    }

    fn notebook_view_out_of_sight(&self, state: &HostState) -> bool {
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        self.strip_places().is_some_and(|places| {
            places.middle.overlap(area).is_none() && !area.contains(places.middle.origin)
        })
    }

    pub(crate) const fn notebook_view_content(&self) -> &NotebookViewContent {
        &self.notebook_view_drawing.content
    }

    pub(crate) fn notebook_view_place(&self) -> Vector {
        let strip_shift = (self.host_state.as_ref()).map_or(0, |state| self.strip_shift(state));
        Vector::new(pixels_from_whole(strip_shift), 0.0)
    }

    fn strip_shift(&self, state: &HostState) -> i32 {
        self.strip_places().map_or(0, |_| {
            let own_column = crate::environment::TextColumn {
                left: 0.0,
                ..self.text_column(state)
            };
            self.picture(state).text_left - own_column.text_left()
        })
    }

    pub(crate) fn notebook_view_content_offset(&self) -> f32 {
        (self.host_state.as_ref()).map_or(0.0, |state| {
            let shift = NotesShift::of(self.bounced_picture(state));
            shift.on_screen(-self.viewport_below_content_origin())
        })
    }

    pub(super) fn viewport_below_content_origin(&self) -> i64 {
        self.notebook_view_drawing
            .content
            .viewport_below_content_origin(self.scrolled_distance_now())
    }

    fn content_picture(&self, state: &HostState) -> ViewportPicture {
        let picture = self.picture(state);
        ViewportPicture {
            text_left: picture.text_left - self.strip_shift(state),
            viewport_below_content_origin: i32::try_from(self.viewport_below_content_origin())
                .unwrap_or(0),
            ..picture
        }
    }

    fn draw_notebook_view(&mut self, state: &HostState, stretch: &Range<u64>) -> PartsOfFrame {
        let picture = self.content_picture(state);
        let shift = NotesShift::of(self.bounced_picture(state));
        let view = (self.view.as_ref()).filter(|_| bounce_leaves_notes_in_sight(shift, state));
        let mut parts = view.map_or_else(Vec::new, |view| {
            self.note_date_parts(view, picture, stretch)
        });
        let list_drag = &self.list_drag.frame;
        let moved = block_moves(list_drag);
        let misspelled = self.misspelled_words_to_draw(stretch);
        let contents = self.viewport_contents(&moved, &misspelled, shift);
        let DrawnNotes {
            parts: note_parts,
            places,
            drawn_again,
        } = view
            .map(|view| draw_notes_in(view, &self.layouts, picture, contents, stretch))
            .unwrap_or_default();
        parts.extend(note_parts);
        let to_app_area = ContentToAppArea::of(self, state, shift);
        let places: Vec<(BlockId, Point)> = places
            .into_iter()
            .map(|(block, at)| (block, to_app_area.point(at)))
            .filter(|(_, at)| at.y < state.area.size.height)
            .collect();
        let parts_shown = view.map_or_else(Vec::new, |view| parts_that_show(view, picture, &parts));
        let selection_rects = to_app_area.fills(&parts_shown, picture.theme.selection);
        let found_word_rects = to_app_area.fills(&parts_shown, picture.theme.found_word);
        let lifted_item = list_drag.lifted_item.and_then(|item| {
            let (_, at) = places.iter().find(|(block, _)| *block == item)?;
            Some(*at)
        });
        let caret_is_shown = self.caret_blink.is_shown(self.frame_time);
        let caret = self.caret_to_draw().filter(|_| caret_is_shown);
        let drawn_stretch = view
            .and_then(|view| drawn_stretch_of(view, stretch, picture))
            .unwrap_or_default();
        if let Some(view) = view {
            parts.extend(self.parts_over_the_text(view, picture, drawn_stretch));
        }
        let covered = stretch_covered(drawn_stretch, &parts);
        self.last_frame = LastFrame {
            blocks: (self.view.as_ref())
                .map(NotebookView::blocks_in_viewport)
                .unwrap_or_default(),
            blocks_drawn_again: drawn_again,
            paper_in_place_of_blocks: self.paper_in_place_of_blocks(),
            scrolled_distance: self.scrolled_distance_now(),
            viewport_offset: self.view.as_ref().map_or(0, NotebookView::viewport_offset),
            shift,
            caret,
            selection_rects,
            found_word_rects,
            blocks_at: places,
            lifted_item,
        };
        self.kept_frame.drawn(state.area);
        PartsOfFrame { parts, covered }
    }

    fn parts_over_the_text(
        &self,
        view: &NotebookView,
        picture: ViewportPicture,
        drawn_stretch: DrawnStretch,
    ) -> impl Iterator<Item = DrawnPart> {
        let parts = [
            self.composing_underlines_part(view, picture),
            self.caret_part(view, picture),
        ];
        (parts.into_iter().flatten()).filter(move |part| part.stretch.overlaps(drawn_stretch))
    }

    fn composing_underlines_part(
        &self,
        view: &NotebookView,
        picture: ViewportPicture,
    ) -> Option<DrawnPart> {
        let block = self.model.composition()?.block();
        let stretch = drawn_stretch_of_block(view, block, picture)?;
        let mut items = DisplayList::new();
        draw_composing_underlines(&self.composing_underlines(picture), picture, &mut items);
        Some(DrawnPart {
            kind: DrawnPartKind::ComposingUnderlines,
            stretch,
            items,
        })
    }

    fn caret_part(&self, view: &NotebookView, picture: ViewportPicture) -> Option<DrawnPart> {
        let caret = self
            .app_drawn_caret_position()
            .filter(|_| self.caret_shows())?;
        let stretch = drawn_stretch_of_block(view, caret.block, picture)?;
        let rect = caret_rect_where_laid_out(view, &self.layouts, caret, picture)?;
        let mut items = DisplayList::new();
        draw_caret(rect, picture, &mut items);
        let part = DrawnPart {
            kind: DrawnPartKind::Caret,
            stretch,
            items,
        };
        let is_drawn = if self.caret_in_viewport().is_some() {
            self.caret_blink.is_shown(self.frame_time)
        } else {
            self.notebook_view_drawing.content.holds_drawing_of(&part)
        };
        is_drawn.then_some(part)
    }

    fn viewport_contents<'a>(
        &'a self,
        moved: &'a [(BlockId, Vector)],
        misspelled: &'a [(BlockId, Vec<Range<usize>>)],
        shift: NotesShift,
    ) -> ViewportContents<'a> {
        ViewportContents {
            selection: self.drawn_selection(),
            found_word: self.found_word_drawn(),
            misspelled,
            moved,
            shown_further_up: -shift.on_screen(0),
        }
    }

    pub(super) fn caret_to_draw(&self) -> Option<Rect> {
        self.caret_in_viewport().filter(|_| self.caret_shows())
    }

    fn caret_shows(&self) -> bool {
        self.model.window_focused()
            && self.model.notebook_view_focused()
            && !self.list_drag.dragging.moves_blocks()
            && !self.dialog_or_settings_pane_shows()
    }

    pub(super) fn started_state(&self) -> Rc<HostState> {
        self.host_state
            .clone()
            .expect("a host draws a frame only after it has started the app")
    }
}

#[derive(Clone, Copy)]
struct ContentToAppArea {
    by_whole_pixels: Vector,
    scroller_fraction: f32,
}

impl ContentToAppArea {
    fn of(shell: &NotebookShell, state: &HostState, shift: NotesShift) -> Self {
        let whole_shift = NotesShift {
            scroller_fraction: 0.0,
            ..shift
        };
        Self {
            by_whole_pixels: Vector::new(
                pixels_from_whole(shell.strip_shift(state)),
                whole_shift.on_screen(-shell.viewport_below_content_origin()),
            ),
            scroller_fraction: shift.scroller_fraction,
        }
    }

    fn point(self, in_content: Point) -> Point {
        in_content
            .moved_by(self.by_whole_pixels)
            .moved_by(Vector::new(0.0, -self.scroller_fraction))
    }

    fn fills(self, parts: &[&DrawnPart], colour: Colour) -> Vec<Rect> {
        (parts.iter())
            .flat_map(|part| filled_with(&part.items, colour))
            .map(|rect| Rect::new(self.point(rect.origin), rect.size))
            .collect()
    }
}

fn bounce_leaves_notes_in_sight(shift: NotesShift, state: &HostState) -> bool {
    pixels_from_whole(shift.bounce).abs() < state.area.size.height
}

fn parts_that_show<'parts>(
    view: &NotebookView,
    picture: ViewportPicture,
    parts: &'parts [DrawnPart],
) -> Vec<&'parts DrawnPart> {
    let shown = drawn_stretch_of(view, &view.viewport_stretch(), picture).unwrap_or_default();
    (parts.iter())
        .filter(|part| part.kind == DrawnPartKind::MovedBlock || part.stretch.overlaps(shown))
        .collect()
}

fn stretch_covered(drawn: DrawnStretch, parts: &[DrawnPart]) -> DrawnStretch {
    let moved_blocks = (parts.iter()).filter(|part| part.kind == DrawnPartKind::MovedBlock);
    moved_blocks.fold(drawn, |covered, part| covered.joined_with(part.stretch))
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
