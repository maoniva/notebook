use host_contract::{Key, KeyEvent, NamedKey};

use crate::describing::{ControlId, DescribedControls};
use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::KeyTaken;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    fn focus_keys(&mut self, key: &KeyEvent) -> bool {
        if !self.focus.may_move_on(key) {
            return false;
        }
        if !KeyboardFocus::is_moved_by(key) {
            let focused = self.focus.focused();
            if focused != self.focus.main() && !self.describes_enabled(focused) {
                self.focus.keep_among(&self.described_controls());
            }
            return false;
        }
        let described = self.checked_descriptions();
        self.focus.keep_among(&DescribedControls::of(&described));
        let overlay_stops = KeyboardFocus::moves_among_stops(key)
            .then(|| self.describe_topmost_overlay_of_views())
            .flatten();
        self.focus
            .handle_key(key, overlay_stops.as_ref().unwrap_or(&described))
    }

    pub(super) fn route_key(&mut self, key: &KeyEvent) -> bool {
        let escape = key.key == Key::Named(NamedKey::Escape);
        if !escape && self.focus_keys(key) {
            return true;
        }
        if escape && self.offer_key_to_held_leaf(key) {
            return true;
        }
        self.route_key_to_views(key) || (escape && self.focus_keys(key))
    }

    fn route_key_to_views(&mut self, key: &KeyEvent) -> bool {
        let focused = self.focus.focused();
        let taken_in_topmost_overlay = self
            .overlays_mounted
            .open_overlays_of_views(&self.tree)
            .last()
            .map_or(KeyTaken::NotHere, |topmost| {
                topmost.offer_key(focused, key, &mut self.requests)
            });
        let taken = match taken_in_topmost_overlay {
            KeyTaken::NotHere | KeyTaken::Ignored => {
                if self.escape_closes_overlay_of_views(key) {
                    return true;
                }
                self.offer_key_under_topmost_overlay_of_views(focused, key)
            }
            _ => taken_in_topmost_overlay,
        };
        match taken {
            KeyTaken::ByFocused => {
                self.focus.key_used();
                true
            }
            KeyTaken::ByViewAround | KeyTaken::ByLeafInside => true,
            KeyTaken::NotHere if self.focus.focused() == self.focus.main() => {
                self.tree.take_key_as_focused(key, &mut self.requests)
            }
            KeyTaken::NotHere | KeyTaken::Ignored => false,
        }
    }

    fn offer_key_under_topmost_overlay_of_views(
        &mut self,
        focused: ControlId,
        key: &KeyEvent,
    ) -> KeyTaken {
        self.overlays_mounted
            .open_overlays_of_views(&self.tree)
            .into_iter()
            .rev()
            .skip(1)
            .map(|lower| lower.offer_key(focused, key, &mut self.requests))
            .find(|taken| !matches!(taken, KeyTaken::NotHere | KeyTaken::Ignored))
            .unwrap_or_else(|| {
                if self.an_overlay_of_views_keeps_key(key) {
                    KeyTaken::ByViewAround
                } else {
                    self.tree.offer_key(focused, key, &mut self.requests)
                }
            })
    }
}
