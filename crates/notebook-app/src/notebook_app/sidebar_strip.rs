use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{
    Point, Rect, Size, pixels_from_whole_u32, whole_pixels_covering, whole_pixels_nearest,
};
use host_contract::{
    EventOutcome, HitKind, HostRequest, HostState, HostTime, PointerEvent, PointerKind,
    PointerPhase, TextInputRequest,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, OpenSidebars, Role,
    SidebarStrip, StripRoom,
};
use notebook_editor::{Action, SidebarArrangement};

use super::NotebookApp;
use super::toolbar::theme_for;

impl NotebookApp {
    /// How far right the strip of the notes sidebar, the notebook view and the info sidebar lies of where the notebook
    /// view fills the screen, or `None` where the sidebars lie beside the notebook view.
    ///
    /// A host sees the frames but not the strip, so this is how a script reads where a pan has taken it.
    #[must_use]
    pub fn strip_offset(&self) -> Option<f32> {
        self.sidebars.strip.as_ref().map(SidebarStrip::offset)
    }

    pub(super) fn open_strip(&mut self, state: HostState, time: HostTime) {
        self.model = self
            .model
            .clone()
            .with_sidebar_arrangement(SidebarArrangement::Strip);
        self.sidebars.strip = Some(SidebarStrip::new(strip_room(state), time));
        self.note_text_column_laid_out(state);
        self.make_note_list(time);
    }

    pub(super) fn follow_room_with_strip(&mut self, state: HostState, time: HostTime) {
        if let Some(strip) = self.sidebars.strip.as_mut() {
            strip.lay_out(strip_room(state), time);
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
        strip.set_open(open, time);
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        true
    }

    /// Offers a finger's event to the strip before anything else. A touch may become a pan only where the design
    /// allows one; once it does, whatever else the touch began is dropped and text input stops, which lowers the
    /// on-screen keyboard. A pan let go settles the open sidebars.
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
        if let Some(open) = response.settled_open {
            self.apply_action(Action::SettleSidebars(sides_from(open)), time);
        }
        if !response.taken {
            return None;
        }
        self.follow_text_column();
        self.keep_note_list_in_place(time);
        self.requests.push(HostRequest::Frame);
        Some(EventOutcome::Handled)
    }

    /// Where the notebook's scroller takes scrolling: the whole app area beside the notebook view, and on the strip
    /// the part of the screen the notebook view and the info sidebar cover, which is empty while the notes sidebar
    /// fills the screen.
    pub(super) fn notebook_scroller_region(&self) -> Rect {
        let Some(state) = self.host_state else {
            return Rect::default();
        };
        let area = state.area.size;
        let left = self.sidebars.strip.as_ref().map_or(0.0, |strip| {
            strip.places().middle.origin.x.clamp(0.0, area.width)
        });
        Rect::new(
            Point::new(left, 0.0),
            Size::new(area.width - left, area.height),
        )
    }

    pub(super) fn strip_holds(&self, point: Point) -> bool {
        self.sidebars.strip.as_ref().is_some_and(|strip| {
            let places = strip.places();
            places.left.shown.contains(point) || places.right.shown.contains(point)
        })
    }

    pub(super) fn describe_strip(&self, descriptions: &mut ControlDescriptions) {
        let Some(strip) = self.sidebars.strip.as_ref() else {
            return;
        };
        let places = strip.places();
        for (place, id, label) in [
            (places.left, "notes sidebar", "Notes Sidebar"),
            (places.right, "info sidebar", "Info Sidebar"),
        ] {
            if place.shown.size.width > 0.0 {
                descriptions.push(ControlDescription {
                    id: ControlId::new(id, 0),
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

    pub(super) fn draw_strip(&self, paper: Colour, display_list: &mut DisplayList) {
        if let (Some(strip), Some(state)) = (self.sidebars.strip.as_ref(), self.host_state) {
            strip.draw(paper, theme_for(state).pane_border, display_list);
        }
    }

    /// Fades the notebook view into the paper at the bottom of the screen on the strip, over the covered bottom and
    /// 10 more, one whole pixel at a time.
    pub(super) fn draw_strip_bottom_fade(&self, paper: Colour, display_list: &mut DisplayList) {
        let (Some(strip), Some(state)) = (self.sidebars.strip.as_ref(), self.host_state) else {
            return;
        };
        let middle = strip.places().middle;
        let depth = whole_pixels_covering(state.area.covered.bottom + BOTTOM_FADE_BEYOND_COVERED);
        let bottom = state.area.size.height;
        for row in 0..depth {
            let share = f64::from(row + 1) / f64::from(depth + 1);
            let alpha = whole_pixels_nearest(f64::from(paper.alpha) * share);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(middle.origin.x, bottom - pixels_from_whole_u32(depth - row)),
                    Size::new(middle.size.width, 1.0),
                ),
                colour: Colour {
                    alpha: u8::try_from(alpha).unwrap_or(paper.alpha),
                    ..paper
                },
            });
        }
    }

    fn pan_may_start_at(&self, point: Point) -> bool {
        !self.notebook_is_scrolling()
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
        if self.text_input_started {
            self.text_input_started = false;
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Stop));
        }
    }
}

const BOTTOM_FADE_BEYOND_COVERED: f32 = 10.0;

const fn strip_room(state: HostState) -> StripRoom {
    StripRoom {
        area: state.area.size,
        covered_top: state.area.covered.top,
        reduce_motion: state.preferences.reduce_motion,
    }
}

const fn sides_from(open: OpenSidebars) -> notebook_editor::OpenSidebars {
    notebook_editor::OpenSidebars {
        notes: open.left,
        info: open.right,
    }
}
