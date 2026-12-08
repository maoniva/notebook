use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole_u32, whole_pixels_covering};
use host_contract::{
    EventOutcome, HitKind, HostRequest, HostState, HostTime, PointerEvent, PointerKind,
    PointerPhase,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, OpenSidebars, Panes,
    PanesPlace, PanesRoom, Role, SidebarPlace, SidebarPlaces,
};
use notebook_editor::{Action, SidebarArrangement};

use super::NotebookShell;
use super::sidebars::INFO_SIDEBAR_CONTROL;
use super::toolbar::theme_for;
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

impl NotebookShell {
    /// How far right the strip of the notes sidebar, the notebook view and the info sidebar lies of where the notebook
    /// view fills the screen, or `None` where the sidebars lie beside the notebook view.
    ///
    /// A host sees the frames but not the strip, so this is how a script reads where a pan has taken it.
    #[must_use]
    pub fn strip_offset(&self) -> Option<f32> {
        let strip = self.sidebars.strip.as_ref()?;
        Some(strip.places()[STRIP_NOTEBOOK_VIEW].content.origin.x)
    }

    /// Keeps `place`, the strip's panes' place, made with the root's values, for the strip to move once the host says
    /// the pointer is a finger.
    pub const fn keep_strip_place(&mut self, place: PanesPlace) {
        self.sidebars.strip_place = Some(place);
    }

    /// Whether the sidebars lie on a phone's strip with the notebook view.
    #[must_use]
    pub const fn sidebars_on_strip(&self) -> bool {
        self.sidebars.strip.is_some()
    }

    pub(super) fn open_strip(&mut self, state: HostState, time: HostTime) {
        self.model = self
            .model
            .clone()
            .with_sidebar_arrangement(SidebarArrangement::Strip);
        let place = self.sidebars.strip_place.expect(
            "the strip's place is made with the root's values, before the host starts the app",
        );
        self.sidebars.strip = Some(Panes::new(
            place,
            &STRIP_SHARES,
            strip_room(state),
            STRIP_NOTEBOOK_VIEW,
        ));
        self.note_text_column_laid_out(state);
        self.make_notebook_switcher();
        self.make_note_list(time);
    }

    pub(super) fn follow_room_with_strip(&mut self, state: HostState) {
        if let Some(strip) = self.sidebars.strip.as_mut() {
            strip.lay_out(strip_room(state));
        }
    }

    pub(super) fn follow_open_sidebars_on_the_strip(
        &mut self,
        open: OpenSidebars,
        time: HostTime,
    ) -> bool {
        let Some(strip) = self.sidebars.strip.as_mut() else {
            return false;
        };
        strip.show(pane_of(open));
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        true
    }

    pub(super) fn jump_strip_to_open_sidebars(&mut self, open: OpenSidebars) {
        if let Some(strip) = self.sidebars.strip.as_mut() {
            strip.jump_to(pane_of(open));
        }
    }

    pub(super) fn strip_backing(&self) -> Option<notebook_notes_sidebar::StripBacking> {
        let state = self.host_state.filter(|_| self.sidebars.strip.is_some())?;
        Some(notebook_notes_sidebar::StripBacking {
            paper: self.bounced_picture(state).theme.paper,
            hairline: theme_for(state).pane_border,
            covered_top: state.area.covered.top,
        })
    }

    pub(super) fn strip_places(&self) -> Option<SidebarPlaces> {
        let strip = self.sidebars.strip.as_ref()?;
        let places = strip.places();
        let (notes, notebook, info) = (
            places[STRIP_NOTES_SIDEBAR],
            places[STRIP_NOTEBOOK_VIEW],
            places[STRIP_INFO_SIDEBAR],
        );
        let offset = notebook.content.origin.x;
        Some(SidebarPlaces {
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
        })
    }

    pub(super) fn strip_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind != PointerKind::Finger || self.sidebars.strip.is_none() {
            return None;
        }
        let may_pan =
            pointer.phase == PointerPhase::Down && self.pan_may_start_at(pointer.position);
        let response = self
            .sidebars
            .strip
            .as_mut()?
            .handle_finger(pointer, may_pan, time);
        if response.pan_started {
            self.drop_touch_for_pan(pointer, time);
        }
        if let Some(pane) = response.settled {
            self.apply_action(Action::SettleSidebars(sides_from(pane)), time);
        }
        if !response.taken {
            return None;
        }
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        self.requests.push(HostRequest::Frame);
        Some(EventOutcome::Handled)
    }

    pub(super) fn notebook_scroller_region(&self) -> Rect {
        let Some(state) = self.host_state else {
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

    pub(super) fn strip_holds(&self, point: Point) -> bool {
        self.strip_places().is_some_and(|places| {
            places.left.shown.contains(point) || places.right.shown.contains(point)
        })
    }

    pub(super) fn describe_strip(&self, descriptions: &mut ControlDescriptions) {
        let Some(places) = self.strip_places() else {
            return;
        };
        for (place, id, label) in [
            (
                places.left,
                ControlId::new("notes sidebar", 0),
                "Notes Sidebar",
            ),
            (places.right, INFO_SIDEBAR_CONTROL, "Info Sidebar"),
        ] {
            if place.shown.size.width > 0.0 {
                descriptions.push(ControlDescription {
                    id,
                    parent: None,
                    role: Role::Group,
                    label: label.to_owned(),
                    value: None,
                    rect: place.shown,
                    states: ControlStates::NONE,
                    place_in_set: None,
                    problem: None,
                });
            }
        }
    }

    /// The paper fading in over the bottom of the strip's notebook view, below the part the host covers: none where
    /// the sidebars lie beside the notebook view.
    #[must_use]
    pub fn strip_bottom_fade(&self) -> Option<StripBottomFade> {
        let state = self.host_state?;
        self.strip_places()?;
        Some(StripBottomFade {
            depth: whole_pixels_covering(state.area.covered.bottom + BOTTOM_FADE_BEYOND_COVERED),
            paper: self.bounced_picture(state).theme.paper,
        })
    }

    fn pan_may_start_at(&self, point: Point) -> bool {
        !self.notebook_is_scrolling()
            && !self.dialog_shows()
            && self.kind_of_hit(point) != HitKind::Toolbar
            && !self.model.selection_owns_the_drag()
    }

    fn drop_touch_for_pan(&mut self, pointer: &PointerEvent, time: HostTime) {
        let cancel = PointerEvent {
            phase: PointerPhase::Cancel,
            button: None,
            ..*pointer
        };
        let _ = self.handle_pointer_beside_the_strip(cancel, time);
        self.apply_action(Action::HideToolbar, time);
        self.stop_toolbar_scrolling();
        self.stop_text_input();
    }
}

const fn strip_room(state: HostState) -> PanesRoom {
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
