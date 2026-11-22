use host_contract::{Key, KeyEvent, KeyState, Modifiers, NamedKey, ScrollerMove};

use super::{List, ListActivation, rows_from};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyMove {
    Next,
    Previous,
    First,
    Last,
    PageDown,
    PageUp,
    Activate,
}

impl List {
    /// Takes a key while it has the keyboard's focus, saying whether it was the list's and what it activated.
    pub(super) fn take_key(&mut self, key: &KeyEvent) -> (bool, Option<ListActivation>) {
        let Some(key_move) = key_move(key) else {
            return (false, None);
        };
        if key.state == KeyState::Released {
            return (true, None);
        }
        let count = self.row_count();
        if count == 0 {
            return (true, None);
        }
        let from = self.keys_on.unwrap_or_else(|| self.starting_row());
        let page = self.rows_in_a_page();
        let to = match key_move {
            KeyMove::Activate => {
                self.keys_on = Some(from);
                return (true, Some(ListActivation::Row(from)));
            }
            KeyMove::Next => (from + 1).min(count - 1),
            KeyMove::Previous => from.saturating_sub(1),
            KeyMove::First => 0,
            KeyMove::Last => count - 1,
            KeyMove::PageDown => (from + page).min(count - 1),
            KeyMove::PageUp => from.saturating_sub(page),
        };
        self.keys_on = Some(to);
        if let Some(offset) = self.offset_revealing(to) {
            self.reveal = None;
            self.scroll.move_to(offset, ScrollerMove::Jump);
            self.keep_rows_wanted();
        }
        (true, None)
    }

    fn starting_row(&self) -> usize {
        self.marked.unwrap_or_else(|| {
            let visible_top = self.visible().map_or(0.0, |visible| visible.origin.y);
            self.rows_wanted()
                .find(|&row| {
                    self.row_rect(row)
                        .is_some_and(|rect| rect.origin.y >= visible_top)
                })
                .unwrap_or(0)
        })
    }

    fn rows_in_a_page(&self) -> usize {
        let Some(place) = self.place else {
            return 1;
        };
        let room = f64::from(place.region.size.height - place.room_above - place.room_below)
            + f64::from(self.theme.sizes.list_row_gap);
        let fit = rows_from((room / f64::from(self.row_pitch())).floor());
        fit.saturating_sub(1).max(1)
    }
}

fn key_move(key: &KeyEvent) -> Option<KeyMove> {
    if key.modifiers != Modifiers::NONE {
        return None;
    }
    match &key.key {
        Key::Named(NamedKey::ArrowDown) => Some(KeyMove::Next),
        Key::Named(NamedKey::ArrowUp) => Some(KeyMove::Previous),
        Key::Named(NamedKey::Home) => Some(KeyMove::First),
        Key::Named(NamedKey::End) => Some(KeyMove::Last),
        Key::Named(NamedKey::PageDown) => Some(KeyMove::PageDown),
        Key::Named(NamedKey::PageUp) => Some(KeyMove::PageUp),
        Key::Named(NamedKey::Enter) => Some(KeyMove::Activate),
        Key::Character(text) if text == " " => Some(KeyMove::Activate),
        _ => None,
    }
}
