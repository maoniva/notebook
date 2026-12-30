use geometry::Point;
use host_contract::{
    HostEvent, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PointerButton, PointerPhase,
};

use crate::describing::{ControlDescriptions, ControlId, DescribedControls};
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayWithFocus;
use crate::view_tree::sent::Sent;

/// The way the focus went into the overlays of views it is in, kept while one is mounted: the overlays it went into,
/// the lowest first and the one it is in last, each with the control it came from and whether that had the text input,
/// for the focus to go back to once the overlay closes, and the paths of the open overlays that got the focus as they
/// opened. An overlay the focus goes back down to from one over it, never having been in it, takes the way into the
/// lowest one entered over it. The control last seen focused spares looking for the overlay again until the focus
/// moves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusWayIntoOverlays {
    last_seen: Option<ControlId>,
    entered: Vec<EnteredOverlay>,
    overlays_focused_as_opened: Vec<u64>,
}

impl FocusWayIntoOverlays {
    /// Remembers the open overlays that have the focus as they open, each by its path with the control the focus goes
    /// to, the topmost last, and gives the control of the topmost one that was not open before.
    pub fn note_open_overlays_and_give_control_of_just_opened(
        &mut self,
        open_now: &[(u64, ControlId)],
    ) -> Option<ControlId> {
        let paths = open_now.iter().map(|(path, _)| *path).collect();
        let before = std::mem::replace(&mut self.overlays_focused_as_opened, paths);
        open_now
            .iter()
            .rev()
            .find(|(path, _)| !before.contains(path))
            .map(|(_, control)| *control)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EnteredOverlay {
    path: u64,
    came_from: Option<ControlId>,
    had_text_input_before: bool,
}

/// The open overlay of views that has the focus, and the paths of those open under it, the lowest first, one of which
/// gets the focus back once it closes.
#[derive(Debug)]
pub struct OverlayWithFocusOverOthers {
    overlay: OverlayWithFocus,
    under: Vec<u64>,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn escape_closes_overlay_of_views(&mut self, key: &KeyEvent) -> bool {
        if key.key != Key::Named(NamedKey::Escape) || key.state != KeyState::Pressed {
            return false;
        }
        if key.repeat {
            return self.closing_action_of_overlay_of_views().is_some();
        }
        self.close_overlay_of_views()
    }

    pub(super) fn close_overlay_of_views_pressed_outside(&mut self, event: &HostEvent) -> bool {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return false;
        };
        let pressed = pointer.phase == PointerPhase::Down
            && pointer.button == Some(PointerButton::Primary)
            && self.closes_overlay_of_views_by_a_press_at(pointer.position);
        if !pressed || !self.close_overlay_of_views() {
            return false;
        }
        self.focus.pointer_pressed();
        true
    }

    pub(super) fn closes_overlay_of_views_by_a_press_at(&self, point: Point) -> bool {
        self.closing_action_of_overlay_of_views().is_some()
            && !self.topmost_overlay_of_views_holds(point)
            && !self.tree.sheet_is_topmost()
    }

    fn close_overlay_of_views(&mut self) -> bool {
        let Some(close) = self.closing_action_of_overlay_of_views() else {
            return false;
        };
        self.requests.send(close);
        true
    }

    fn closing_action_of_overlay_of_views(&self) -> Option<Sent<A>> {
        if !self.overlays_mounted.has_overlay_of_views() {
            return None;
        }
        self.tree.closing_action_of_open_overlay_of_views()
    }

    fn overlay_with_focus(&self) -> Option<OverlayWithFocus> {
        let focused = self.focus.focused();
        if !self.overlays_mounted.has_overlay_of_views()
            || !self.focus.may_be_in_an_overlay(focused)
        {
            return None;
        }
        self.tree.overlay_of_views_with_focus(focused, None)
    }

    pub(super) fn overlay_with_focus_and_those_under_it(
        &self,
    ) -> Option<OverlayWithFocusOverOthers> {
        let overlay = self.overlay_with_focus()?;
        let under = self
            .overlays_mounted
            .paths_of_overlays_of_views_under(&self.tree, overlay.path);
        Some(OverlayWithFocusOverOthers { overlay, under })
    }

    pub(super) fn note_focus_way_into_overlays(&mut self) {
        if !self.overlays_mounted.has_overlay_of_views() {
            self.focus_way_into_overlays = FocusWayIntoOverlays::default();
            return;
        }
        let focused = self.focus.focused();
        let before = self.focus_way_into_overlays.last_seen.replace(focused);
        if before == Some(focused) {
            return;
        }
        let Some(overlay) = self.overlay_with_focus() else {
            self.focus_way_into_overlays.entered.clear();
            return;
        };
        let entered = &self.focus_way_into_overlays.entered;
        if let Some(place) = entered.iter().position(|entry| entry.path == overlay.path) {
            self.focus_way_into_overlays.entered.truncate(place + 1);
            return;
        }
        let under = self
            .overlays_mounted
            .paths_of_overlays_of_views_under(&self.tree, overlay.path);
        let still_under = entered
            .iter()
            .rposition(|entry| under.contains(&entry.path))
            .map_or(0, |place| place + 1);
        let way_in = entered.get(still_under).copied();
        let entry = EnteredOverlay {
            path: overlay.path,
            came_from: way_in.map_or(before, |left| left.came_from),
            had_text_input_before: way_in.map_or_else(
                || before.is_some_and(|control| self.would_have_text_input(control)),
                |left| left.had_text_input_before,
            ),
        };
        self.focus_way_into_overlays.entered.truncate(still_under);
        self.focus_way_into_overlays.entered.push(entry);
    }

    fn would_have_text_input(&self, control: ControlId) -> bool {
        let mut has_it = false;
        self.overlays_mounted
            .visit_tree_and_open(&self.tree, &mut |views| {
                has_it = has_it || views.has_text_input_while_focus_on(control);
            });
        has_it
            || (control == self.focus.main() && self.tree.leaf_holding_own_text_input().is_some())
    }

    pub(super) fn give_focus_back_once_closed(&mut self, closed: &OverlayWithFocusOverOthers) {
        let OverlayWithFocusOverOthers { overlay, under } = closed;
        if self.tree.open_overlay_at(overlay.path).is_some() {
            return;
        }
        let topmost_under =
            (under.iter().rev()).find_map(|path| self.describe_open_overlay_at(*path));
        if let Some(lower) = topmost_under {
            let control = self
                .control_of_lower_overlay_to_give_focus_to(&lower, &overlay.openers)
                .unwrap_or_else(|| self.focus.main());
            self.focus.move_to(control, FocusCause::App);
            return;
        }
        let described = self.checked_descriptions();
        let in_reach = DescribedControls::of(&described);
        let control = self
            .control_to_give_text_input_back_to(&in_reach)
            .or_else(|| opener_that_takes_keys(&overlay.openers, &described));
        match control {
            Some(control) => self.focus.move_to(control, FocusCause::App),
            None => {
                self.focus.go_back_to_start(&in_reach, FocusCause::App);
            }
        }
    }

    fn control_of_lower_overlay_to_give_focus_to(
        &self,
        lower: &ControlDescriptions,
        openers: &[ControlId],
    ) -> Option<ControlId> {
        let in_lower = DescribedControls::of(lower);
        self.focus_way_into_overlays
            .entered
            .iter()
            .rev()
            .filter_map(|entry| entry.came_from)
            .find(|control| in_lower.describes_enabled(*control))
            .or_else(|| opener_that_takes_keys(openers, lower))
            .or_else(|| KeyboardFocus::first_stop(lower))
    }

    fn control_to_give_text_input_back_to(
        &self,
        in_reach: &DescribedControls,
    ) -> Option<ControlId> {
        self.focus_way_into_overlays
            .entered
            .iter()
            .rev()
            .filter(|entry| entry.had_text_input_before)
            .filter_map(|entry| entry.came_from)
            .find(|control| self.focus.may_focus(*control, in_reach))
    }
}

fn opener_that_takes_keys(
    openers: &[ControlId],
    described: &ControlDescriptions,
) -> Option<ControlId> {
    openers
        .iter()
        .copied()
        .find(|opener| KeyboardFocus::takes_keys_among(*opener, described))
}
