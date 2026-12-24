use host_contract::{
    HostEvent, HostEventKind, Key, KeyEvent, KeyState, NamedKey, PointerButton, PointerPhase,
};

use crate::keyboard_focus::FocusCause;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayHoldingFocus;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn close_overlay_of_views_by_escape(&mut self, key: &KeyEvent) -> bool {
        key.key == Key::Named(NamedKey::Escape)
            && key.state == KeyState::Pressed
            && self.close_overlay_of_views()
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
        if !self.overlay_of_views_mounted {
            return false;
        }
        let Some(close) = self.tree.close_of_open_overlay_of_views() else {
            return false;
        };
        self.requests.send(close);
        true
    }

    pub(super) fn overlay_holding_focus(&self) -> Option<OverlayHoldingFocus> {
        let focused = self.focus.focused();
        if !self.overlay_of_views_mounted || !self.focus.may_be_in_an_overlay(focused) {
            return None;
        }
        self.tree.overlay_of_views_holding(focused, None)
    }

    pub(super) fn give_focus_back_once_closed(&mut self, held: OverlayHoldingFocus) {
        if self.tree.has_open_overlay_at(held.path) {
            return;
        }
        match held.opener.filter(|opener| self.describes_enabled(*opener)) {
            Some(opener) => self.focus.move_to(opener, FocusCause::App),
            None => {
                self.focus
                    .go_back_to_start(&self.described_controls(), FocusCause::App);
            }
        }
    }
}
