use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size, pixels_from_whole_u32, whole_pixels_covering};
use host_contract::{HostRequest, HostState, HostTime};
use interface_kit::{OpenSidebars, PanesPlace, PanesRoom, SidebarPlace, SidebarPlaces};
use notebook_drawing::NOTES_SIDEBAR_WIDTHS;
use notebook_editor::{Action, SidebarArrangement};

use super::NotebookShell;
use super::note_list::OpenedNoteList;
use super::sidebars::sides_of;
use crate::environment::paper;
use crate::theme::BOTTOM_FADE_BEYOND_COVERED;

/// The shares of the screen's width the strip's panes take, from the left: the notes sidebar the whole width, the
/// notebook view the whole width, and the info sidebar 0.6 of it.
pub const STRIP_SHARES: [f64; 3] = [1.0, 1.0, 0.6];

/// The rows of paper over the bottom of the strip's notebook view, each more opaque than the one above it, so that
/// the notes fade out above the part of the screen the host covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripBottomFade {
    /// How many device-independent rows it fades over, up from the bottom.
    pub depth: u32,
    /// The paper it fades to.
    pub paper: Colour,
}

impl StripBottomFade {
    /// The fade over the bottom of the strip's notebook view in `state`, below the part the host covers.
    pub fn over_notebook_view(state: &HostState) -> Self {
        Self {
            depth: whole_pixels_covering(state.area.covered.bottom + BOTTOM_FADE_BEYOND_COVERED),
            paper: paper(state),
        }
    }

    /// Draws it over the bottom of `size`.
    pub fn draw(self, size: Size, display_list: &mut DisplayList) {
        let Self { depth, paper } = self;
        for row in 0..depth {
            let share = f64::from(row + 1) / f64::from(depth + 1);
            let alpha = geometry::opacity_nearest(f64::from(paper.alpha) * share);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(0.0, size.height - pixels_from_whole_u32(depth - row)),
                    Size::new(size.width, 1.0),
                ),
                colour: Colour { alpha, ..paper },
            });
        }
    }
}

const STRIP_NOTES_SIDEBAR: usize = 0;
const STRIP_NOTEBOOK_VIEW: usize = 1;
const STRIP_INFO_SIDEBAR: usize = 2;

const STRIP_RESTS_WITHIN_PIXELS: f32 = 0.5;

impl NotebookShell {
    /// How far right the strip of the notes sidebar, the notebook view and the info sidebar lies of where the notebook
    /// view fills the screen, or `None` where the sidebars lie beside the notebook view.
    ///
    /// A host sees the frames but not the strip, so this is how a script reads where a pan has taken it.
    #[must_use]
    pub fn strip_offset(&self) -> Option<f32> {
        let strip = self.sidebars.laid_out_strip()?;
        Some(strip.places()[STRIP_NOTEBOOK_VIEW].content.origin.x)
    }

    pub(super) fn strip_rests_on_the_notebook_view(&self) -> bool {
        self.sidebars
            .laid_out_strip()
            .is_some_and(PanesPlace::is_still)
            && self
                .strip_offset()
                .is_some_and(|offset| offset.abs() < STRIP_RESTS_WITHIN_PIXELS)
    }

    /// Keeps `place`, the strip's panes' place, made with the root's values, for the strip to move once the host says
    /// the pointer is a finger.
    pub const fn keep_strip_place(&mut self, place: PanesPlace) {
        self.sidebars.strip_place = Some(place);
    }

    /// Whether the sidebars lie on a phone's strip with the notebook view.
    #[must_use]
    pub const fn sidebars_on_strip(&self) -> bool {
        self.sidebars.laid_out_strip().is_some()
    }

    pub(super) fn open_strip(&mut self, state: &HostState, time: HostTime) {
        let notes_sidebar_was_open =
            (self.library.sidebars_at_open().notes).is_some_and(|notes| notes.open);
        let open = notebook_editor::OpenSidebars {
            notes: notes_sidebar_was_open && !self.launch_opens_at_a_new_note(),
            info: false,
        };
        self.model = self
            .model
            .clone()
            .with_sidebar_arrangement(SidebarArrangement::Strip)
            .with_open_sidebars(open);
        if open.notes != notes_sidebar_was_open {
            self.save_whether_notes_sidebar_is_open(open.notes);
        }
        let place = self.sidebars.strip_place.expect(
            "the strip's place is made with the root's values, before the host starts the app",
        );
        place.rest_in(strip_room(state), pane_of(sides_of(open)));
        self.sidebars.strip_laid_out = true;
        if open.notes && state.area.covered == Insets::ZERO {
            self.sidebars.opened_note_list = OpenedNoteList::AwaitsCoveredParts;
        }
        self.note_text_column_laid_out(state);
        self.make_notebook_switcher();
        self.make_note_list(time);
    }

    pub(super) fn follow_room_with_strip(&self, state: &HostState) {
        if let Some(strip) = self.sidebars.laid_out_strip() {
            strip.lay_out(strip_room(state));
        }
    }

    pub(super) fn follow_open_sidebars_on_the_strip(
        &mut self,
        open: OpenSidebars,
        time: HostTime,
    ) -> bool {
        let Some(strip) = self.sidebars.laid_out_strip() else {
            return false;
        };
        strip.show(pane_of(open));
        self.save_whether_notes_sidebar_is_open(open.left);
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        true
    }

    fn save_whether_notes_sidebar_is_open(&mut self, open: bool) {
        self.library
            .keep_notes_sidebar_open(open, u32::from(NOTES_SIDEBAR_WIDTHS.first));
    }

    pub(super) fn jump_strip_to_open_sidebars(&self, open: OpenSidebars) {
        if let Some(strip) = self.sidebars.laid_out_strip() {
            strip.jump_to(pane_of(open));
        }
    }

    pub(super) fn strip_places(&self) -> Option<SidebarPlaces> {
        self.sidebars.laid_out_strip().map(strip_sidebar_places)
    }

    /// Whether a finger's touch going down on the strip may become its pan: not while the notebook view scrolls, a
    /// dialog shows or the selection owns the drag.
    #[must_use]
    pub fn strip_pan_may_start(&self) -> bool {
        !self.notebook_is_scrolling()
            && !self.dialog_or_settings_pane_shows()
            && !self.model.selection_owns_the_drag()
    }

    /// Follows the strip's pan starting at `time`, once the kit has cancelled the touch for the notebook view's leaf:
    /// the toolbar hides, out of the person's reach at once, and text input stops, which ends the selection where the
    /// platform runs the selection gestures.
    pub fn start_strip_pan(&mut self, time: HostTime) {
        self.forget_settings_pane_after_slide();
        self.apply_action(Action::HideToolbar, time);
        self.put_toolbar_out_of_reach();
        self.stop_text_input();
    }

    /// Opens the sidebars the strip settles on, `pane` of its panes, as the finger lifts at `time`, and follows it with
    /// the text column and the note list.
    pub fn settle_strip(&mut self, pane: usize, time: HostTime) {
        self.apply_action(Action::SettleSidebars(sides_from(pane)), time);
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn notebook_scroller_region(&self) -> Rect {
        let Some(state) = &self.host_state else {
            return Rect::default();
        };
        let area = state.area.size;
        let left = self
            .strip_places()
            .map_or(0.0, |places| places.middle.origin.x.clamp(0.0, area.width));
        Rect::new(
            Point::new(left, 0.0),
            Size::new(area.width - left, area.height),
        )
    }

    pub(super) fn strip_side_panes_hold(&self, point: Point) -> bool {
        self.strip_places()
            .is_some_and(|places| places.a_sidebar_shows_at(point))
    }
}

pub(super) fn strip_sidebar_places(strip: PanesPlace) -> SidebarPlaces {
    let places = strip.places();
    let (notes, notebook, info) = (
        places[STRIP_NOTES_SIDEBAR],
        places[STRIP_NOTEBOOK_VIEW],
        places[STRIP_INFO_SIDEBAR],
    );
    let offset = notebook.content.origin.x;
    SidebarPlaces {
        left: SidebarPlace {
            content: notes.content,
            shown: notes.shown,
            progress: (offset / notebook.content.size.width.max(1.0)).clamp(0.0, 1.0),
        },
        middle: notebook.content,
        right: SidebarPlace {
            content: info.content,
            shown: info.shown,
            progress: (-offset / info.content.size.width.max(1.0)).clamp(0.0, 1.0),
        },
    }
}

const fn strip_room(state: &HostState) -> PanesRoom {
    PanesRoom {
        area: state.area.size,
        reduce_motion: state.preferences.reduce_motion,
    }
}

const fn pane_of(open: OpenSidebars) -> usize {
    if open.left {
        STRIP_NOTES_SIDEBAR
    } else if open.right {
        STRIP_INFO_SIDEBAR
    } else {
        STRIP_NOTEBOOK_VIEW
    }
}

const fn sides_from(pane: usize) -> notebook_editor::OpenSidebars {
    notebook_editor::OpenSidebars {
        notes: pane == STRIP_NOTES_SIDEBAR,
        info: pane == STRIP_INFO_SIDEBAR,
    }
}
