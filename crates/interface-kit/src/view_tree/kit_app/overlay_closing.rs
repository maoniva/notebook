use host_contract::{
    HostEvent, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PointerButton, PointerPhase,
};

use crate::describing::DescribedControls;
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayWithFocus;
use crate::view_tree::sent::Sent;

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
        if !self.overlays_mounted.has_one_of_views() {
            return None;
        }
        self.tree.closing_action_of_open_overlay_of_views()
    }

    pub(super) fn overlay_with_focus(&self) -> Option<OverlayWithFocus> {
        let focused = self.focus.focused();
        if !self.overlays_mounted.has_one_of_views() || !self.focus.may_be_in_an_overlay(focused) {
            return None;
        }
        self.tree.overlay_of_views_with_focus(focused, None)
    }

    pub(super) fn give_focus_back_once_closed(&mut self, overlay: OverlayWithFocus) {
        if self.tree.has_open_overlay_at(overlay.path) {
            return;
        }
        let described = self.checked_descriptions();
        match overlay
            .opener
            .filter(|opener| KeyboardFocus::takes_keys_among(*opener, &described))
        {
            Some(opener) => self.focus.move_to(opener, FocusCause::App),
            None => {
                self.focus
                    .go_back_to_start(&DescribedControls::of(&described), FocusCause::App);
            }
        }
    }
}
