use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{CoveredTop, HostState, HostTime};
use notebook_drawing::{
    ViewportContents, ViewportPicture, draw_caret, draw_composing_underlines,
    draw_viewport_with_moved_blocks,
};
use notebook_editor::InterfaceModel;
use notebook_model::BlockId;
use notebook_view::{NotebookView, PlacedBlock};

use super::list_dragging::block_moves;
use super::{NotebookShell, Screen};
use crate::caret_placing::NotesShift;

/// The notebook view's drawing in its own coordinates, which its leaf draws, and a number that changes with it.
#[derive(Clone, Debug, Default)]
pub(super) struct OwnDrawing {
    items: DisplayList,
    number: u64,
    due: bool,
}

impl OwnDrawing {
    pub(super) const fn draw_for_warm_up(&mut self) {
        self.due = true;
    }

    pub(super) fn put_back_after_warm_up(&mut self, kept: Self) {
        let number = if kept.items == self.items {
            self.number
        } else {
            self.number + 1
        };
        *self = Self { number, ..kept };
    }
}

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
    /// dragged list item, the text size and window focus.
    ///
    /// The model is drawn but not shown whole, so this is how a test sees that drawing leaves it as it was.
    #[must_use]
    pub const fn interface_model(&self) -> &InterfaceModel {
        &self.model
    }

    pub(super) fn advance_frame(&mut self, time: HostTime) {
        self.remember_selection_head_note();
        self.frame_time = time;
        self.advance_to(time);
        self.own_drawing.due = true;
    }

    /// Draws the notebook view for the frame being drawn, in its own coordinates, once the frame has moved the shell
    /// on and unless the last frame is kept; its number changes only when what it draws does.
    pub(crate) fn draw_notebook_view_when_due(&mut self) {
        if !std::mem::take(&mut self.own_drawing.due) || self.drawn_frame_kept() {
            return;
        }
        let Some(state) = self.host_state else {
            return;
        };
        let mut drawn = DisplayList::new();
        self.draw_notebook_view(state, &mut drawn);
        if self.notebook_view_out_of_sight(state) {
            self.last_frame = LastFrame {
                scrolled_distance: self.last_frame.scrolled_distance,
                viewport_offset: self.last_frame.viewport_offset,
                shift: self.last_frame.shift,
                ..LastFrame::default()
            };
        }
        let place = self.notebook_view_place();
        let mut own = DisplayList::new();
        for item in drawn.into_items() {
            own.push(item.moved_by(Vector::new(-place.x, -place.y)));
        }
        if own != self.own_drawing.items {
            self.own_drawing.items = own;
            self.own_drawing.number += 1;
        }
    }

    /// Whether the strip holds the notebook view wholly out of the app area, where the frame draws none of it.
    fn notebook_view_out_of_sight(&self, state: HostState) -> bool {
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        self.strip_places().is_some_and(|places| {
            places.middle.overlap(area).is_none() && !area.contains(places.middle.origin)
        })
    }

    /// What the notebook view draws, in its own coordinates.
    pub(crate) const fn notebook_view_items(&self) -> &DisplayList {
        &self.own_drawing.items
    }

    /// A number that changes whenever what the notebook view draws does.
    pub(crate) const fn notebook_view_drawing_number(&self) -> u64 {
        self.own_drawing.number
    }

    /// How far the notebook view's own coordinates lie from the app area's, as its shell places it: right by where
    /// the strip puts its text, and up by the scroller's fraction of a pixel, which its group's offset carries.
    pub(crate) fn notebook_view_place(&self) -> Vector {
        let Some(state) = self.host_state else {
            return Vector::new(0.0, 0.0);
        };
        let picture = self.bounced_picture(state);
        let strip_shift = self.strip_places().map_or(0, |_| {
            let own_column = crate::environment::TextColumn {
                left: 0.0,
                ..self.text_column(state)
            };
            picture.text_left - crate::environment::picture(state, own_column).text_left
        });
        Vector::new(
            geometry::pixels_from_whole(strip_shift),
            -picture.scroller_fraction,
        )
    }

    /// How far a host's scroller lies past the whole pixel under it, which the notebook view's group is moved up by.
    pub(crate) fn notebook_scroller_fraction(&self) -> f32 {
        self.host_state
            .map_or(0.0, |state| self.bounced_picture(state).scroller_fraction)
    }

    /// The paper under everything, once the host has started the app.
    pub(crate) fn paper(&self) -> Option<Colour> {
        self.host_state
            .map(|state| self.picture(state).theme.paper)
    }

    pub(super) fn draw_screen(&mut self, screen: Screen, display_list: &mut DisplayList) {
        let state = self.started_state();
        match screen {
            Screen::NotebookViewInput | Screen::Toolbar => {}
            Screen::StripFade => {
                let paper = self.bounced_picture(state).theme.paper;
                self.draw_strip_bottom_fade(paper, display_list);
            }
            Screen::Sidebars => {
                let paper = self.bounced_picture(state).theme.paper;
                self.draw_sidebars(paper, display_list);
            }
            Screen::KeyboardFocus => {
                if self.keyboard_focus.shows() && !self.dialog_shows() {
                    let theme = super::toolbar::theme_for(state);
                    let controls = interface_kit::DescribesControls::control_descriptions(self);
                    self.keyboard_focus.draw(&controls, &theme, display_list);
                }
            }
            Screen::CoveredTop => {
                draw_fade_under_covered_top(state, self.bounced_picture(state), display_list);
            }
        }
    }

    fn draw_notebook_view(&mut self, state: HostState, display_list: &mut DisplayList) {
        let time = self.frame_time;
        let picture = self.bounced_picture(state);
        let list_drag = &self.list_drag.frame;
        let moved = block_moves(list_drag);
        let contents = self.viewport_contents(&moved);
        let (mut drawn, places, blocks) = self.view.as_ref().map_or_else(
            || (DisplayList::new(), Vec::new(), Vec::new()),
            |view| {
                let (display_list, places) =
                    draw_viewport_with_moved_blocks(view, &self.layouts, picture, contents);
                (display_list, places, view.blocks_in_viewport())
            },
        );
        let selection_rects = filled_with(&drawn, picture.theme.selection);
        let found_word_rects = filled_with(&drawn, picture.theme.found_word);
        let lifted_item = list_drag.lifted_item.and_then(|item| {
            places
                .iter()
                .find(|(block, _)| *block == item)
                .map(|(_, at)| *at)
        });
        let underlines = self.composing_underlines(picture);
        draw_composing_underlines(&underlines, picture, &mut drawn);
        let caret = self
            .caret_to_draw()
            .filter(|_| self.caret_blink.is_shown(time));
        if let Some(rect) = caret {
            draw_caret(rect, picture, &mut drawn);
        }
        self.draw_new_note_control(state, time, &mut drawn);
        self.draw_new_note_pull(&mut drawn);
        self.last_frame = LastFrame {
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
        };
        self.kept_frame.drawn(state.area);
        for item in drawn.into_items() {
            display_list.push(item);
        }
    }

    fn viewport_contents<'a>(&'a self, moved: &'a [(BlockId, Vector)]) -> ViewportContents<'a> {
        ViewportContents {
            selection: self.drawn_selection(),
            found_word: self.found_word_drawn(),
            moved,
        }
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
