use std::collections::HashMap;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};

use crate::outline::rounded_path;
use crate::{ControlDescription, ControlDescriptions, ControlId, ControlState, Role, Theme};

/// What gave a control the keyboard's focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusCause {
    /// A press of the pointer on it, after which the focus is not drawn.
    Pointer,
    /// A key, after which the focus is drawn.
    Key,
    /// The app, which leaves whether it is drawn as it was.
    App,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EnteredDialog {
    dialog: ControlId,
    returns_to: ControlId,
}

/// Which one control has the keyboard's focus: where typed text and the keys that are not shortcuts go.
///
/// The focus starts on the main control, the one that takes typing when nothing else does, or on the control the app
/// starts it on. Tab and Shift+Tab move it from stop to stop among the controls described, in their order and going
/// round, except out of a text area, where Tab is the text's own and Ctrl+Tab and Ctrl+Shift+Tab move it instead; a
/// control inside a text field, such as its clear button, is no stop. Escape, and a focused control that is gone or
/// disabled, give it back to the control it started on while that may have it, and to the main control otherwise. A
/// dialog keeps it among its own controls until it closes, and then gives it back to where it was. It is drawn only
/// after a key moved it, until the pointer next presses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardFocus {
    main: ControlId,
    focused_at_start: Option<ControlId>,
    focused: ControlId,
    shows: bool,
    dialogs: Vec<EnteredDialog>,
}

impl KeyboardFocus {
    /// The focus, on `main`, the control that takes typing when nothing else does.
    #[must_use]
    pub const fn new(main: ControlId) -> Self {
        Self {
            main,
            focused_at_start: None,
            focused: main,
            shows: false,
            dialogs: Vec::new(),
        }
    }

    /// Makes `control` the control focused at start, where Escape and a vanished focus give the focus back to, and
    /// moves the focus to it while the focus is on the main control. The kit calls it once, as soon as a view marked to
    /// have the focus at the start describes a control: when the app is made, or after the event or frame that first
    /// lays such a view out, so that a key or a press that moved the focus off the main control before keeps it there.
    pub fn start_on(&mut self, control: ControlId) {
        self.focused_at_start = Some(control);
        if self.focused == self.main {
            self.focused = control;
        }
    }

    /// The control the focus started on, or would have started on had nothing moved it first, once a view marked to
    /// have the focus at the start described it.
    #[must_use]
    pub const fn focused_at_start(&self) -> Option<ControlId> {
        self.focused_at_start
    }

    /// Gives the focus back to the control it started on while that may have it among `controls`, and to the main
    /// control otherwise, and says whether that moved it.
    pub fn go_back_to_start(&mut self, controls: &ControlDescriptions, by: FocusCause) -> bool {
        let before = self.focused;
        let to = self
            .focused_at_start
            .filter(|control| self.may_focus(*control, controls))
            .unwrap_or(self.main);
        self.move_to(to, by);
        self.focused != before
    }

    /// The control that has the focus.
    #[must_use]
    pub const fn focused(&self) -> ControlId {
        self.focused
    }

    /// The control that takes typing when nothing else does.
    #[must_use]
    pub const fn main(&self) -> ControlId {
        self.main
    }

    /// Whether the focus is drawn: a key moved it or used it since the pointer last pressed.
    #[must_use]
    pub const fn shows(&self) -> bool {
        self.shows
    }

    /// Moves the focus if `key` is one that moves it between `controls`, and says whether it took the key; Tab with no
    /// stop to move to is not taken.
    pub fn handle_key(&mut self, key: &KeyEvent, controls: &ControlDescriptions) -> bool {
        if key.state == KeyState::Released {
            return false;
        }
        let control = key.modifiers.contains(ModifierKey::Control);
        let backward = key.modifiers.contains(ModifierKey::Shift);
        match &key.key {
            Key::Named(NamedKey::Tab) if control || !self.is_on_text_area(controls) => {
                self.move_among(controls, backward)
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight)
                if key.modifiers == Modifiers::NONE =>
            {
                self.move_within_group(controls, key.key == Key::Named(NamedKey::ArrowLeft))
            }
            Key::Named(NamedKey::Escape) if self.dialogs.is_empty() => {
                self.go_back_to_start(controls, FocusCause::App)
            }
            _ => false,
        }
    }

    /// Whether `key` may move the focus or leave it to the focused control's own keys, which only knowing the
    /// controls can settle: on the main control only Tab moves it, and Escape while the focus started on another
    /// control, so a user can skip describing its controls for any other key there.
    #[must_use]
    pub fn may_move_on(&self, key: &KeyEvent) -> bool {
        self.focused != self.main
            || (key.state == KeyState::Pressed
                && (key.key == Key::Named(NamedKey::Tab)
                    || (key.key == Key::Named(NamedKey::Escape)
                        && self.focused_at_start.is_some())))
    }

    /// A press of the pointer gave `control` the focus, or the app or a key did.
    pub const fn move_to(&mut self, control: ControlId, by: FocusCause) {
        self.focused = control;
        match by {
            FocusCause::Pointer => self.shows = false,
            FocusCause::Key => self.shows = true,
            FocusCause::App => {}
        }
    }

    /// A key used the focused control, such as pressing a button, so that the focus is drawn.
    pub const fn key_used(&mut self) {
        self.shows = true;
    }

    /// The pointer pressed, so that the focus is no longer drawn. It stays where it is.
    pub const fn pointer_pressed(&mut self) {
        self.shows = false;
    }

    /// A dialog opened: the focus goes to `first`, and stays among the dialog's controls until it closes.
    pub fn enter(&mut self, dialog: ControlId, first: ControlId) {
        self.dialogs.push(EnteredDialog {
            dialog,
            returns_to: self.focused,
        });
        self.focused = first;
        self.shows = true;
    }

    /// The dialog closed: the focus goes back to where it was when the dialog opened.
    pub fn leave(&mut self, dialog: ControlId) {
        if let Some(place) = self
            .dialogs
            .iter()
            .rposition(|entered| entered.dialog == dialog)
        {
            self.focused = self.dialogs[place].returns_to;
            self.dialogs.truncate(place);
        }
    }

    /// Puts the focus right after the controls changed: a focused control that is gone or disabled gives the focus
    /// back to the control it started on, or to the main control when that may not have it.
    pub fn keep_among(&mut self, controls: &ControlDescriptions) {
        if !self.may_focus(self.focused, controls) {
            self.go_back_to_start(controls, FocusCause::App);
        }
    }

    /// Whether `control` may have the focus among `controls`: it is the main control, or `controls` describe it and
    /// it is not disabled.
    #[must_use]
    pub fn may_focus(&self, control: ControlId, controls: &ControlDescriptions) -> bool {
        control == self.main
            || controls.as_slice().iter().any(|description| {
                description.id == control && !description.states.contains(ControlState::Disabled)
            })
    }

    /// Whether the ring around the focused control is drawn: the focus shows and is not on the main control.
    #[must_use]
    pub fn ring_shows(&self) -> bool {
        self.shows && self.focused != self.main
    }

    /// Adds a ring around the focused control as `controls` describe it, while the focus is drawn and is not on the
    /// main control. A list draws its own ring, around the row its keys are on.
    pub fn draw(
        &self,
        controls: &ControlDescriptions,
        theme: &Theme,
        display_list: &mut DisplayList,
    ) {
        if !self.shows || self.focused == self.main {
            return;
        }
        let Some(focused) = controls
            .as_slice()
            .iter()
            .find(|description| description.id == self.focused && description.role != Role::List)
        else {
            return;
        };
        draw_focus_ring(focused.rect, theme, display_list);
    }

    fn is_on_text_area(&self, controls: &ControlDescriptions) -> bool {
        controls
            .as_slice()
            .iter()
            .find(|description| description.id == self.focused)
            .is_some_and(|description| description.role == Role::TextArea)
    }

    fn move_among(&mut self, controls: &ControlDescriptions, backward: bool) -> bool {
        let stops = self.stops(controls);
        if stops.is_empty() {
            return false;
        }
        let count = stops.len();
        let at = self.group_holding_focus(controls).unwrap_or(self.focused);
        let to = match stops.iter().position(|&stop| stop == at) {
            Some(place) if backward => (place + count - 1) % count,
            Some(place) => (place + 1) % count,
            None if backward => count - 1,
            None => 0,
        };
        self.focused = stops[to];
        self.shows = true;
        true
    }

    fn group_holding_focus(&self, controls: &ControlDescriptions) -> Option<ControlId> {
        let all = controls.as_slice();
        let parent = all
            .iter()
            .find(|description| description.id == self.focused)?
            .parent?;
        all.iter()
            .find(|description| description.id == parent)
            .filter(|group| is_group_of_buttons(group, all))
            .map(|group| group.id)
    }

    fn move_within_group(&mut self, controls: &ControlDescriptions, backward: bool) -> bool {
        let all = controls.as_slice();
        let on_group = all.iter().any(|description| {
            description.id == self.focused && is_group_of_buttons(description, all)
        });
        let Some(group) = on_group
            .then_some(self.focused)
            .or_else(|| self.group_holding_focus(controls))
        else {
            return false;
        };
        let parts: Vec<ControlId> = all
            .iter()
            .filter(|description| {
                description.parent == Some(group)
                    && is_stop(description)
                    && description.rect.size.width > 0.0
            })
            .map(|description| description.id)
            .collect();
        let to = match (
            parts.iter().position(|&part| part == self.focused),
            backward,
        ) {
            (Some(place), true) => place.checked_sub(1).or(Some(place)),
            (Some(place), false) => Some((place + 1).min(parts.len().saturating_sub(1))),
            (None, true) => parts.len().checked_sub(1),
            (None, false) => (!parts.is_empty()).then_some(0),
        };
        if let Some(to) = to {
            self.focused = parts[to];
            self.shows = true;
        }
        true
    }

    fn stops(&self, controls: &ControlDescriptions) -> Vec<ControlId> {
        let all = controls.as_slice();
        let parents: HashMap<ControlId, Option<ControlId>> = all
            .iter()
            .map(|description| (description.id, description.parent))
            .collect();
        let within_dialog = |id: ControlId| {
            self.dialogs.last().is_none_or(|entered| {
                let mut at = Some(id);
                while let Some(current) = at {
                    if current == entered.dialog {
                        return true;
                    }
                    at = parents.get(&current).copied().flatten();
                }
                false
            })
        };
        let group_stops: Vec<ControlId> = all
            .iter()
            .filter(|description| is_group_of_buttons(description, all))
            .map(|description| description.id)
            .collect();
        let text_fields: Vec<ControlId> = all
            .iter()
            .filter(|description| description.role == Role::TextField)
            .map(|description| description.id)
            .collect();
        all.iter()
            .filter(|description| {
                description.parent.is_none_or(|parent| {
                    !group_stops.contains(&parent) && !text_fields.contains(&parent)
                }) && (group_stops.contains(&description.id) || is_stop(description))
                    && description.rect.size.width > 0.0
                    && within_dialog(description.id)
            })
            .map(|description| description.id)
            .collect()
    }
}

/// Adds the focus ring around `rect`, outside it by half the ring's width.
pub fn draw_focus_ring(rect: Rect, theme: &Theme, display_list: &mut DisplayList) {
    let width = f32::from(theme.sizes.focus_ring_width);
    let ring = Rect::new(
        Point::new(rect.origin.x - width / 2.0, rect.origin.y - width / 2.0),
        Size::new(rect.size.width + width, rect.size.height + width),
    );
    let radius = f32::from(theme.sizes.focus_ring_corner_radius).min(ring.size.height / 2.0);
    display_list.push(DisplayItem::StrokePath {
        path: rounded_path(ring, radius),
        width,
        colour: theme.focus_ring,
    });
}

/// Whether `key` presses the button that has the keyboard's focus: Return or Space, pressed and not repeated.
#[must_use]
pub fn presses_button(key: &KeyEvent) -> bool {
    key.state == KeyState::Pressed
        && !key.repeat
        && match &key.key {
            Key::Named(NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        }
}

/// Whether `key` opens a menu button's menu while it has the keyboard's focus: Return, Space, Down or Up.
#[must_use]
pub fn opens_menu(key: &KeyEvent) -> bool {
    key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::Enter | NamedKey::ArrowDown | NamedKey::ArrowUp) => true,
            Key::Character(text) => text == " " && !key.repeat,
            Key::Named(_) => false,
        }
}

const fn is_stop(description: &ControlDescription) -> bool {
    let enabled = !description.states.contains(ControlState::Disabled);
    match description.role {
        Role::Button | Role::MenuButton | Role::TextField => enabled,
        Role::List | Role::Calendar | Role::TextArea => true,
        _ => false,
    }
}

fn is_group_of_buttons(group: &ControlDescription, all: &[ControlDescription]) -> bool {
    if group.role != Role::Group {
        return false;
    }
    let mut parts = all
        .iter()
        .filter(|description| description.parent == Some(group.id))
        .peekable();
    parts.peek().is_some()
        && parts.all(|part| matches!(part.role, Role::Button | Role::Segment | Role::MenuButton))
}
