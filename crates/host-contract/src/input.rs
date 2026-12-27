use std::time::Duration;

use geometry::{Point, Vector};

use crate::{HostTime, PointerKind, TextDirection, TextUnit};

/// A mouse, a finger or a pen doing something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerEvent {
    /// Which pointer this is.
    pub pointer: PointerId,
    /// What kind of pointer this is.
    pub kind: PointerKind,
    /// What the pointer did.
    pub phase: PointerPhase,
    /// Where the pointer is.
    pub position: Point,
    /// The button that went down or up, on [`PointerPhase::Down`] and [`PointerPhase::Up`] only.
    pub button: Option<PointerButton>,
    /// The modifier keys held down.
    pub modifiers: Modifiers,
    /// How long before the event's time the pointer did this, by the platform's own time for it. A platform may keep a
    /// touch until the screen refreshes before it tells the host. Zero where the platform gives no time of its own.
    pub told_late_by: Duration,
}

impl PointerEvent {
    /// When the pointer did this, told in an event of the time `told_at`: the time to work out a pointer's speed by.
    #[must_use]
    pub const fn done_at(&self, told_at: HostTime) -> HostTime {
        HostTime(told_at.0.saturating_sub(self.told_late_by))
    }
}

/// Which pointer an event is about. A mouse is always `PointerId(0)`; each touch gets its own number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PointerId(pub u64);

/// What a pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerPhase {
    /// The pointer came over the app area.
    Enter,
    /// The pointer moved.
    Move,
    /// A button went down, or a finger or pen touched.
    Down,
    /// A button went up, or a finger or pen lifted.
    Up,
    /// The platform took the pointer away. The app drops whatever the pointer had started.
    Cancel,
    /// The pointer left the app area.
    Leave,
}

/// A button of a mouse or a pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    /// The main button, or a touch.
    Primary,
    /// The button that opens a menu.
    Secondary,
    /// The middle button, often the wheel.
    Middle,
    /// The button that goes back.
    Back,
    /// The button that goes forward.
    Forward,
}

/// The modifier keys held down: a set of [`ModifierKey`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    held_keys: u8,
}

impl Modifiers {
    /// No modifier key held down.
    pub const NONE: Self = Self { held_keys: 0 };

    /// These modifiers with `key` held down too.
    #[must_use]
    pub const fn with(self, key: ModifierKey) -> Self {
        Self {
            held_keys: self.held_keys | key_bit(key),
        }
    }

    /// Whether `key` is held down.
    #[must_use]
    pub const fn contains(self, key: ModifierKey) -> bool {
        self.held_keys & key_bit(key) != 0
    }
}

const fn key_bit(key: ModifierKey) -> u8 {
    match key {
        ModifierKey::Shift => 1,
        ModifierKey::Control => 2,
        ModifierKey::Alt => 4,
        ModifierKey::Command => 8,
    }
}

/// A modifier key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModifierKey {
    /// Shift.
    Shift,
    /// Control.
    Control,
    /// Alt, which is ⌥ on an Apple keyboard.
    Alt,
    /// ⌘ on an Apple keyboard, and the Super or Windows key elsewhere.
    Command,
}

/// A key going down or up.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    /// Which key.
    pub key: Key,
    /// Whether it went down or up.
    pub state: KeyState,
    /// Whether this press is the platform's own key repeat.
    pub repeat: bool,
    /// The modifier keys held down.
    pub modifiers: Modifiers,
    /// What the key would type, if it types: text that [`can_be_typed`].
    pub text: Option<String>,
}

/// Whether `text`, which a platform reports for a key, can be typed: it holds something, and no control character,
/// as a platform may report for Backspace, Return, Tab or Escape.
#[must_use]
pub fn can_be_typed(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

/// A key, as the keyboard layout names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A key that stands for characters, such as `"a"` or `"A"` with shift.
    Character(String),
    /// A key with a name.
    Named(NamedKey),
}

/// The keys an editor names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedKey {
    /// Enter, or Return.
    Enter,
    /// Tab.
    Tab,
    /// Backspace, which deletes backwards.
    Backspace,
    /// Delete, which deletes forwards.
    Delete,
    /// Escape.
    Escape,
    /// The left arrow.
    ArrowLeft,
    /// The right arrow.
    ArrowRight,
    /// The up arrow.
    ArrowUp,
    /// The down arrow.
    ArrowDown,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Any other key without text.
    Unidentified,
}

/// Whether a key went down or up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyState {
    /// The key went down.
    Pressed,
    /// The key went up.
    Released,
}

/// Scrolling input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollEvent {
    /// How far to scroll. A positive `y` moves the viewport towards the end of what is scrolled.
    pub delta: ScrollDelta,
    /// Which gesture, if any, the input is part of.
    pub phase: ScrollPhase,
    /// Where the pointer is.
    pub position: Point,
    /// The modifier keys held down.
    pub modifiers: Modifiers,
}

/// How far to scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollDelta {
    /// Lines, from a wheel that clicks. The app turns them into pixels.
    Lines(Vector),
    /// Pixels, from a trackpad or a smooth wheel.
    Pixels(Vector),
}

/// Which gesture, if any, scrolling input is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollPhase {
    /// A wheel, with no gesture around it.
    Wheel,
    /// Fingers went down on a trackpad.
    FingerStart,
    /// Fingers moved on a trackpad.
    FingerMove,
    /// Fingers lifted from a trackpad.
    FingerEnd,
}

/// A named editing command from the platform's input system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextCommand {
    /// Break the line where the selection is.
    InsertLineBreak,
    /// Delete the selection, or one unit next to the caret.
    Delete {
        /// Which side of the caret.
        direction: TextDirection,
        /// How much.
        unit: TextUnit,
    },
    /// Move the selection head.
    Move {
        /// Which way.
        direction: TextDirection,
        /// How far.
        unit: TextUnit,
        /// Whether the selection anchor stays, so the selection grows or shrinks.
        extend: bool,
    },
    /// Select everything.
    SelectAll,
    /// Cut the selection.
    Cut,
    /// Copy the selection.
    Copy,
    /// Paste.
    Paste,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Turn bold on or off.
    ToggleBold,
    /// Turn italic on or off.
    ToggleItalic,
    /// Turn underline on or off.
    ToggleUnderline,
}
