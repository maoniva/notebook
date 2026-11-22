use host_contract::{EventOutcome, Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};

use crate::script::script_host::ScriptHost;
use crate::script::words::Values;

const MODIFIER_WORDS: &[(&str, ModifierKey)] = &[
    ("shift", ModifierKey::Shift),
    ("control", ModifierKey::Control),
    ("alt", ModifierKey::Alt),
    ("command", ModifierKey::Command),
];

const KEY_WORDS: &[(&str, NamedKey)] = &[
    ("tab", NamedKey::Tab),
    ("return", NamedKey::Enter),
    ("escape", NamedKey::Escape),
    ("backspace", NamedKey::Backspace),
    ("delete", NamedKey::Delete),
    ("up", NamedKey::ArrowUp),
    ("down", NamedKey::ArrowDown),
    ("left", NamedKey::ArrowLeft),
    ("right", NamedKey::ArrowRight),
    ("home", NamedKey::Home),
    ("end", NamedKey::End),
];

const KEYS: &str = "a key: tab, return, space, escape, backspace, delete, up, down, left, right, home, end, \
                    page up, page down or one character in quotes";

/// Reads the key a `press key` step names, after any modifier keys held with it, as the key's press.
pub fn read_key(values: &mut Values) -> Result<KeyEvent, String> {
    let mut modifiers = Modifiers::NONE;
    while let Some(modifier) = MODIFIER_WORDS
        .iter()
        .find(|(word, _)| values.next_is(word))
        .map(|(_, modifier)| *modifier)
    {
        values.word("a modifier key")?;
        modifiers = modifiers.with(modifier);
    }
    let (key, text) = read_key_name(values)?;
    Ok(KeyEvent {
        key,
        state: KeyState::Pressed,
        repeat: false,
        modifiers,
        text,
    })
}

fn read_key_name(values: &mut Values) -> Result<(Key, Option<String>), String> {
    if values.peek().is_some_and(|word| word.quoted) {
        let text = values.word("a character in quotes")?.text.clone();
        if text.chars().count() != 1 {
            return Err(format!("a key in quotes is one character, not \"{text}\""));
        }
        return Ok((Key::Character(text.clone()), Some(text)));
    }
    if values.next_is("space") {
        values.exactly("space")?;
        return Ok((Key::Character(" ".to_owned()), Some(" ".to_owned())));
    }
    if values.next_is("page") {
        values.exactly("page")?;
        let key = values.one_of(
            "up or down",
            &[("up", NamedKey::PageUp), ("down", NamedKey::PageDown)],
        )?;
        return Ok((Key::Named(key), None));
    }
    Ok((Key::Named(values.one_of(KEYS, KEY_WORDS)?), None))
}

pub fn press_key(host: &mut dyn ScriptHost, key: &KeyEvent) -> EventOutcome {
    let outcome = host.send_key(key.clone());
    host.send_key(KeyEvent {
        state: KeyState::Released,
        ..key.clone()
    });
    outcome
}
