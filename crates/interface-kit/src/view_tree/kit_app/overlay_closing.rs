use host_contract::{
    HostEvent, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PointerButton, PointerPhase,
};

use crate::describing::{ControlId, DescribedControls};
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayWithFocus;
use crate::view_tree::sent::Sent;

/// The way the focus went into the overlays of views it is in, kept while one is mounted: the overlays it went into,
/// one from another, with the one it is in last, each with the control it came from and whether that had the text
/// input, for the focus to go back to once the overlay closes. The control last seen focused spares looking for the
/// overlay again until the focus moves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusWayIntoOverlays {
    last_seen: Option<ControlId>,
    entered: Vec<EnteredOverlay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EnteredOverlay {
    path: u64,
    came_from: Option<ControlId>,
    had_text_input_before: bool,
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
            && !self.overlay_of_views_holds(pointer.position);
        if !pressed || !self.close_overlay_of_views() {
            return false;
        }
        self.focus.pointer_pressed();
        true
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

    pub(super) fn overlay_with_focus(&self) -> Option<OverlayWithFocus> {
        let focused = self.focus.focused();
        if !self.overlays_mounted.has_overlay_of_views()
            || !self.focus.may_be_in_an_overlay(focused)
        {
            return None;
        }
        self.tree.overlay_of_views_with_focus(focused, None)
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
        let had_text_input_before =
            before.is_some_and(|control| self.would_have_text_input(control));
        self.focus_way_into_overlays.entered.push(EnteredOverlay {
            path: overlay.path,
            came_from: before,
            had_text_input_before,
        });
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

    fn control_to_go_back_to(&self, described: &DescribedControls) -> Option<ControlId> {
        let entered = &self.focus_way_into_overlays.entered;
        (0..entered.len()).rev().find_map(|place| {
            let overlay = entered[place];
            let came_from_open_overlay = place
                .checked_sub(1)
                .is_some_and(|under| self.tree.has_open_overlay_at(entered[under].path));
            KeyboardFocus::first_stop(&self.describe_open_overlay_at(overlay.path)).or_else(|| {
                overlay
                    .came_from
                    .filter(|_| overlay.had_text_input_before || came_from_open_overlay)
                    .filter(|control| self.focus.may_focus(*control, described))
            })
        })
    }

    pub(super) fn give_focus_back_once_closed(&mut self, overlay: OverlayWithFocus) {
        if self.tree.has_open_overlay_at(overlay.path) {
            return;
        }
        let described = self.checked_descriptions();
        let in_reach = DescribedControls::of(&described);
        if let Some(control) = self.control_to_go_back_to(&in_reach) {
            self.focus.move_to(control, FocusCause::App);
            return;
        }
        match overlay
            .opener
            .filter(|opener| KeyboardFocus::takes_keys_among(*opener, &described))
        {
            Some(opener) => self.focus.move_to(opener, FocusCause::App),
            None => {
                self.focus.go_back_to_start(&in_reach, FocusCause::App);
            }
        }
    }
}
