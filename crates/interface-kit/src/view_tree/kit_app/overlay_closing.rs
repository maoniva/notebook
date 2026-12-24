use host_contract::{
    HostEvent, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PointerButton, PointerPhase,
};

use crate::describing::{ControlId, DescribedControls};
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayWithFocus;
use crate::view_tree::sent::Sent;

/// The way the focus went into the overlays of views it is in, kept while one is mounted: the overlays it went into, one
/// from another, with the one it is in last, and the control last seen focused, which spares looking for it again until
/// the focus moves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusWayIntoOverlays {
    last_seen: Option<ControlId>,
    entered: Vec<EnteredOverlay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EnteredOverlay {
    path: u64,
    had_text_input_before: Option<ControlId>,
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

    pub(super) fn follow_focus_into_overlays(&mut self) {
        if !self.overlays_mounted.has_overlay_of_views() {
            self.way_into_overlays = FocusWayIntoOverlays::default();
            return;
        }
        let focused = self.focus.focused();
        let before = self.way_into_overlays.last_seen.replace(focused);
        if before == Some(focused) {
            return;
        }
        let Some(overlay) = self.overlay_with_focus() else {
            self.way_into_overlays.entered.clear();
            return;
        };
        let entered = &self.way_into_overlays.entered;
        if let Some(place) = entered.iter().position(|entry| entry.path == overlay.path) {
            self.way_into_overlays.entered.truncate(place + 1);
            return;
        }
        let had_text_input_before = before.filter(|control| self.has_text_input_from(*control));
        self.way_into_overlays.entered.push(EnteredOverlay {
            path: overlay.path,
            had_text_input_before,
        });
    }

    fn has_text_input_from(&self, focused: ControlId) -> bool {
        let mut has_it = false;
        self.overlays_mounted
            .visit_tree_and_open(&self.tree, &mut |views| {
                has_it = has_it || views.has_text_input_while_focus_on(focused);
            });
        has_it
            || (focused == self.focus.main() && self.tree.leaf_holding_own_text_input().is_some())
    }

    fn control_with_text_input_before_closed_overlays(
        &self,
        described: &DescribedControls,
    ) -> Option<ControlId> {
        (self.way_into_overlays.entered.iter().rev())
            .take_while(|entry| !self.tree.has_open_overlay_at(entry.path))
            .filter_map(|entry| entry.had_text_input_before)
            .find(|control| {
                self.focus.may_focus(*control, described) && self.has_text_input_from(*control)
            })
    }

    pub(super) fn give_focus_back_once_closed(&mut self, overlay: OverlayWithFocus) {
        if self.tree.has_open_overlay_at(overlay.path) {
            return;
        }
        let described = self.checked_descriptions();
        let in_reach = DescribedControls::of(&described);
        if let Some(control) = self.control_with_text_input_before_closed_overlays(&in_reach) {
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
