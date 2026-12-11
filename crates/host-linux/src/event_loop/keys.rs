use host_contract::{App, HostTime, Key, ModifierKey, Modifiers, NamedKey};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{ModifiersState, NamedKey as WinitNamedKey};

use crate::window_host::{KeyPress, WindowHost};

pub(super) fn modifiers_of(state: ModifiersState) -> Modifiers {
    [
        (state.shift_key(), ModifierKey::Shift),
        (state.control_key(), ModifierKey::Control),
        (state.alt_key(), ModifierKey::Alt),
        (state.meta_key(), ModifierKey::Command),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(Modifiers::NONE, |modifiers, (_, key)| modifiers.with(key))
}

pub(super) const fn is_key_press(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput {
            event: winit::event::KeyEvent {
                state: ElementState::Pressed,
                ..
            },
            is_synthetic: false,
            ..
        }
    )
}

pub(super) fn pass_key<A: App>(
    host: &mut WindowHost<A>,
    event: &winit::event::KeyEvent,
    now: HostTime,
) {
    let key = key_of(&event.logical_key);
    match event.state {
        ElementState::Pressed => host.press_key(
            KeyPress {
                key,
                text: event.text.as_ref().map(ToString::to_string),
                repeat: event.repeat,
            },
            now,
        ),
        ElementState::Released => host.release_key(key, now),
    };
}

fn key_of(key: &winit::keyboard::Key) -> Key {
    match key {
        winit::keyboard::Key::Character(text) => Key::Character(text.to_string()),
        winit::keyboard::Key::Named(named) => Key::Named(named_key(*named)),
        _ => Key::Named(NamedKey::Unidentified),
    }
}

const fn named_key(key: WinitNamedKey) -> NamedKey {
    match key {
        WinitNamedKey::Enter => NamedKey::Enter,
        WinitNamedKey::Tab => NamedKey::Tab,
        WinitNamedKey::Backspace => NamedKey::Backspace,
        WinitNamedKey::Delete => NamedKey::Delete,
        WinitNamedKey::Escape => NamedKey::Escape,
        WinitNamedKey::ArrowLeft => NamedKey::ArrowLeft,
        WinitNamedKey::ArrowRight => NamedKey::ArrowRight,
        WinitNamedKey::ArrowUp => NamedKey::ArrowUp,
        WinitNamedKey::ArrowDown => NamedKey::ArrowDown,
        WinitNamedKey::Home => NamedKey::Home,
        WinitNamedKey::End => NamedKey::End,
        WinitNamedKey::PageUp => NamedKey::PageUp,
        WinitNamedKey::PageDown => NamedKey::PageDown,
        _ => NamedKey::Unidentified,
    }
}
