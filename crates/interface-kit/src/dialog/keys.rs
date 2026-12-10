use host_contract::{HostEvent, Key, KeyEvent, KeyState, ModifierKey, NamedKey};

use super::{Dialog, DialogButtonKind, DialogPart, DialogResponse};
use crate::text_field::FieldHost;

impl Dialog {
    pub(super) fn take_key(
        &mut self,
        event: &HostEvent,
        key: &KeyEvent,
        host: FieldHost,
    ) -> DialogResponse {
        let is_tab = matches!(key.key, Key::Named(NamedKey::Tab));
        if self.focused == DialogPart::Field && !is_tab {
            let response = self.take_on_field(event, host);
            let has_text = matches!(&key.key, Key::Character(_));
            if response.taken || has_text || key.state == KeyState::Released {
                return response;
            }
        }
        let taken = DialogResponse {
            taken: true,
            ..DialogResponse::default()
        };
        if key.state != KeyState::Pressed {
            return taken;
        }
        if self.focused == DialogPart::Calendar
            && let Some(calendar) = self.calendar.as_mut()
        {
            let response = calendar.handle_key(key);
            if response.taken {
                return DialogResponse {
                    redraw: response.redraw,
                    ..taken
                };
            }
        }
        let pressed = match &key.key {
            Key::Named(NamedKey::Tab) => {
                self.move_focus(key.modifiers.contains(ModifierKey::Shift));
                return DialogResponse {
                    redraw: true,
                    tell_text_input: None,
                    ..taken
                };
            }
            Key::Named(NamedKey::Enter) => match self.focused {
                DialogPart::Button(index)
                    if self.buttons[index].kind == DialogButtonKind::Cancel =>
                {
                    Some(self.buttons[index].key)
                }
                _ => self.press_return(),
            },
            Key::Named(NamedKey::Escape) => self.cancel_key(),
            Key::Character(text) if text == " " && !key.repeat => match self.focused {
                DialogPart::Button(index) if self.button_enabled(index) => {
                    Some(self.buttons[index].key)
                }
                _ => None,
            },
            _ => None,
        };
        DialogResponse {
            redraw: pressed.is_some() || self.touched,
            pressed,
            ..taken
        }
    }

    pub(super) fn press_return(&mut self) -> Option<u32> {
        let index = self.buttons.iter().rposition(|button| {
            matches!(
                button.kind,
                DialogButtonKind::Default | DialogButtonKind::Destructive
            )
        })?;
        if self.button_enabled(index) {
            Some(self.buttons[index].key)
        } else {
            self.touched = true;
            None
        }
    }

    pub(super) fn cancel_key(&self) -> Option<u32> {
        self.buttons
            .iter()
            .find(|button| button.kind == DialogButtonKind::Cancel)
            .map(|button| button.key)
    }

    fn stops(&self) -> Vec<DialogPart> {
        self.field
            .iter()
            .map(|_| DialogPart::Field)
            .chain(self.calendar.iter().map(|_| DialogPart::Calendar))
            .chain(
                (0..self.buttons.len())
                    .filter(|&index| self.button_enabled(index))
                    .map(DialogPart::Button),
            )
            .collect()
    }

    fn move_focus(&mut self, backward: bool) {
        let stops = self.stops();
        if stops.is_empty() {
            return;
        }
        let count = stops.len();
        let to = match stops.iter().position(|&stop| stop == self.focused) {
            Some(place) if backward => (place + count - 1) % count,
            Some(place) => (place + 1) % count,
            None => 0,
        };
        self.set_focused(stops[to]);
    }

    pub(super) fn set_focused(&mut self, part: DialogPart) {
        self.focused = part;
        if let Some(field) = self.field.as_mut() {
            field.set_focused(part == DialogPart::Field);
        }
    }
}
