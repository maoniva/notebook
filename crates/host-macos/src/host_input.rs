use std::time::Duration;

use geometry::Point;
use host_contract::{
    App, EventOutcome, KeyState, Modifiers, PointerButton, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};

use super::key_presses::{KeyTaker, PlatformKey, key_event};
use super::text_commands::text_command_for_selector;
use host_apple::ScrollerHost;

/// Where a key press goes after the host has given it to whoever takes it first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRoute {
    /// The app took it, and nothing else may see it.
    Taken,
    /// The text input system takes it now, through `interpretKeyEvents:`.
    ToInputSystem,
    /// Nobody took it, and the platform may use it, as for a shortcut of its own.
    ToPlatform,
}

/// The keys whose presses reached the app, so that only their releases follow them there.
#[derive(Debug, Default)]
pub struct KeysToApp {
    pressed: Vec<u16>,
}

/// Gives the app a key press, or leaves it to the text input system, as [`key_event`] decides.
///
/// While something over the text takes the keys, such as an open menu, the app has a key that types first too, unless
/// text is composed. A press the app ignores goes on to the text input system too, while text input is started, and
/// back to the platform otherwise.
pub fn press_key<A: App>(
    host: &mut ScrollerHost<A>,
    keys: &mut KeysToApp,
    key: PlatformKey<'_>,
    typing: Typing,
) -> KeyRoute {
    let composing = host
        .with_text_input_at(typing.now, |document| document.marked_range().is_some())
        .unwrap_or(false);
    let (event, taker) = key_event(key, KeyState::Pressed, typing.repeat, composing);
    let input_system_has_typing_keys = composing || !host.takes_keys_before_text_input();
    match taker {
        KeyTaker::InputSystem if typing.started && input_system_has_typing_keys => {
            KeyRoute::ToInputSystem
        }
        KeyTaker::InputSystem | KeyTaker::App => {
            if !keys.pressed.contains(&key.key_code) {
                keys.pressed.push(key.key_code);
            }
            match host.send_key(event, typing.now) {
                EventOutcome::Handled => KeyRoute::Taken,
                EventOutcome::Ignored if typing.started => KeyRoute::ToInputSystem,
                EventOutcome::Ignored => KeyRoute::ToPlatform,
            }
        }
    }
}

/// Gives the app a key release, if the app had its press.
pub fn release_key<A: App>(
    host: &mut ScrollerHost<A>,
    keys: &mut KeysToApp,
    key: PlatformKey<'_>,
    now: host_contract::HostTime,
) {
    let Some(place) = keys.pressed.iter().position(|code| *code == key.key_code) else {
        return;
    };
    keys.pressed.remove(place);
    let (event, _) = key_event(key, KeyState::Released, false, false);
    let _ = host.send_key(event, now);
}

/// What a key press needs besides the key: the host's time, whether the platform repeats the key and whether text
/// input is started.
#[derive(Clone, Copy, Debug)]
pub struct Typing {
    /// Whether the press is the platform's own key repeat.
    pub repeat: bool,
    /// The host's time now.
    pub now: host_contract::HostTime,
    /// Whether the app started text input and has not stopped it.
    pub started: bool,
}

/// What the mouse did at `position`, a point of the app area, `told_late_by` before now, as the contract says it.
#[must_use]
pub const fn mouse_event(
    phase: PointerPhase,
    button: Option<PointerButton>,
    position: Point,
    modifiers: Modifiers,
    told_late_by: Duration,
) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position,
        button,
        modifiers,
        told_late_by,
    }
}

/// Sends the app the text command an `AppKit` selector names, as the text input system's typing made it, or does
/// nothing when it names none the contract has.
pub fn do_command<A: App>(
    host: &mut ScrollerHost<A>,
    selector: &str,
    now: host_contract::HostTime,
) -> EventOutcome {
    text_command_for_selector(selector).map_or(EventOutcome::Ignored, |command| {
        host.send_typed_command(command, now)
    })
}
