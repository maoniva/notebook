use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey, can_be_typed};

use crate::outline::rounded_path;
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, DescribedControls, Role,
    Theme,
};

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
enum ScrollToFocus {
    NotWanted,
    Wanted,
    Waits,
}

enum FocusKey {
    AmongStops {
        backward: bool,
        with_control_key: bool,
    },
    WithinGroup {
        backward: bool,
    },
    BackToStart,
}

impl FocusKey {
    fn of(key: &KeyEvent) -> Option<Self> {
        if key.state == KeyState::Released {
            return None;
        }
        match key.key {
            Key::Named(NamedKey::Tab) => Some(Self::AmongStops {
                backward: key.modifiers.contains(ModifierKey::Shift),
                with_control_key: key.modifiers.contains(ModifierKey::Control),
            }),
            Key::Named(NamedKey::ArrowLeft) if key.modifiers == Modifiers::NONE => {
                Some(Self::WithinGroup { backward: true })
            }
            Key::Named(NamedKey::ArrowRight) if key.modifiers == Modifiers::NONE => {
                Some(Self::WithinGroup { backward: false })
            }
            Key::Named(NamedKey::Escape) if !key.repeat => Some(Self::BackToStart),
            _ => None,
        }
    }
}

/// Which one control has the keyboard's focus: where typed text and the keys that are not shortcuts go.
///
/// The focus starts on the main control, the one that takes typing when nothing else does, or on the control the app
/// starts it on, which may come later while the focus is still on the main control. Tab and Shift+Tab move it from stop
/// to stop among the controls described, in their order and going round, except out of a text area, where Tab is the
/// text's own and Ctrl+Tab and Ctrl+Shift+Tab move it instead; a control inside a text field, such as its clear button,
/// is no stop. Escape, but for its repeats while held, and a focused control that is gone or disabled, give it back to
/// the control it started on while that may have it, and to the main control otherwise. It is drawn only after a key
/// moved it, until the pointer next presses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardFocus {
    main: ControlId,
    focused_at_start: Option<ControlId>,
    focused: ControlId,
    shows: bool,
    scroll_to_focus: ScrollToFocus,
    event_scrolls_to_focus: bool,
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
            scroll_to_focus: ScrollToFocus::NotWanted,
            event_scrolls_to_focus: true,
        }
    }

    /// Makes `control` the control focused at start, where Escape and a vanished focus give the focus back to, and
    /// moves the focus to it only while the focus is on the main control, so a focus the user moved first stays.
    pub fn start_on(&mut self, control: ControlId) {
        self.focused_at_start = Some(control);
        if self.focused == self.main {
            self.move_to(control, FocusCause::App);
        }
    }

    #[must_use]
    pub(crate) const fn focused_at_start(&self) -> Option<ControlId> {
        self.focused_at_start
    }

    /// Gives the focus back to the control it started on while that may have it among `controls`, and to the main
    /// control otherwise, and says whether that moved it.
    pub fn go_back_to_start(&mut self, controls: &DescribedControls, by: FocusCause) -> bool {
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

    /// Moves the focus if `key` is one that moves it between `controls`, and says whether it took the key; Tab with no
    /// stop to move to is not taken, nor Left and Right in a group of segments alone, which are its own.
    pub fn handle_key(&mut self, key: &KeyEvent, controls: &ControlDescriptions) -> bool {
        match FocusKey::of(key) {
            Some(FocusKey::AmongStops {
                backward,
                with_control_key,
            }) if with_control_key || !self.is_on_text_area(controls) => {
                self.move_among(controls, backward)
            }
            Some(FocusKey::WithinGroup { backward }) => self.move_within_group(controls, backward),
            Some(FocusKey::BackToStart) => {
                self.go_back_to_start(&DescribedControls::of(controls), FocusCause::App)
            }
            Some(FocusKey::AmongStops { .. }) | None => false,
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

    /// Whether `key` is one of the keys that move the focus, whatever controls it moves among.
    #[must_use]
    pub fn is_moved_by(key: &KeyEvent) -> bool {
        FocusKey::of(key).is_some()
    }

    pub(crate) fn moves_among_stops(key: &KeyEvent) -> bool {
        matches!(FocusKey::of(key), Some(FocusKey::AmongStops { .. }))
    }

    pub(crate) fn takes_keys_among(control: ControlId, controls: &ControlDescriptions) -> bool {
        let all = controls.as_slice();
        all.iter()
            .find(|description| description.id == control)
            .is_some_and(|description| {
                is_stop(description) || is_group_of_buttons(description, all)
            })
    }

    pub(crate) fn may_be_in_an_overlay(&self, control: ControlId) -> bool {
        control != self.main && Some(control) != self.focused_at_start
    }

    /// A press of the pointer gave `control` the focus, or the app or a key did.
    pub fn move_to(&mut self, control: ControlId, by: FocusCause) {
        if control != self.focused || by == FocusCause::Pointer {
            self.scroll_to_focus = if self.event_scrolls_to_focus && by != FocusCause::Pointer {
                ScrollToFocus::Wanted
            } else {
                ScrollToFocus::NotWanted
            };
        }
        self.focused = control;
        match by {
            FocusCause::Pointer => self.shows = false,
            FocusCause::Key => self.shows = true,
            FocusCause::App => {}
        }
    }

    pub(crate) const fn event_scrolls_to_focus(&self) -> bool {
        self.event_scrolls_to_focus
    }

    pub(crate) const fn set_event_scrolls_to_focus(&mut self, scrolls: bool) {
        self.event_scrolls_to_focus = scrolls;
    }

    pub(crate) const fn scroll_to_focus_wanted(&self) -> bool {
        matches!(self.scroll_to_focus, ScrollToFocus::Wanted)
    }

    pub(crate) const fn take_scroll_to_focus_wanted(&mut self) -> bool {
        let wanted = self.scroll_to_focus_wanted();
        if wanted {
            self.scroll_to_focus = ScrollToFocus::NotWanted;
        }
        wanted
    }

    pub(crate) const fn want_scroll_to_focus(&mut self) {
        self.scroll_to_focus = ScrollToFocus::Wanted;
    }

    pub(crate) const fn let_scroll_to_focus_wait(&mut self) {
        self.scroll_to_focus = ScrollToFocus::Waits;
    }

    pub(crate) const fn scroll_to_focus_waits(&self) -> bool {
        matches!(self.scroll_to_focus, ScrollToFocus::Waits)
    }

    pub(crate) const fn want_the_scroll_that_waits(&mut self) {
        if self.scroll_to_focus_waits() {
            self.scroll_to_focus = ScrollToFocus::Wanted;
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

    /// Puts the focus right after the controls changed: a focused control that is gone or disabled gives the focus
    /// back to the control it started on, or to the main control when that may not have it.
    pub fn keep_among(&mut self, controls: &DescribedControls) {
        if !self.may_focus(self.focused, controls) {
            self.go_back_to_start(controls, FocusCause::App);
        }
    }

    /// Whether `control` may have the focus among `controls`: it is the main control, or `controls` describe it and
    /// it is not disabled.
    #[must_use]
    pub fn may_focus(&self, control: ControlId, controls: &DescribedControls) -> bool {
        control == self.main || controls.describes_enabled(control)
    }

    /// Whether the ring around the focused control is drawn: the focus shows and is not on the main control.
    #[must_use]
    pub fn ring_shows(&self) -> bool {
        self.shows && self.focused != self.main
    }

    fn is_on_text_area(&self, controls: &ControlDescriptions) -> bool {
        controls
            .as_slice()
            .iter()
            .find(|description| description.id == self.focused)
            .is_some_and(|description| description.role == Role::TextArea)
    }

    fn move_among(&mut self, controls: &ControlDescriptions, backward: bool) -> bool {
        let stops = Self::stops(controls);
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
        self.move_by_key_to(stops[to]);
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
        if holds_segments_alone(group, all) {
            return false;
        }
        let parts: Vec<ControlId> = (controls.shown_at_some_offset())
            .filter(|description| description.parent == Some(group) && is_stop(description))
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
            self.move_by_key_to(parts[to]);
        }
        true
    }

    const fn move_by_key_to(&mut self, control: ControlId) {
        self.focused = control;
        self.shows = true;
        self.scroll_to_focus = ScrollToFocus::Wanted;
    }

    pub(crate) fn first_stop(controls: &ControlDescriptions) -> Option<ControlId> {
        Self::stops(controls).first().copied()
    }

    pub(crate) fn stops(controls: &ControlDescriptions) -> Vec<ControlId> {
        let all = controls.as_slice();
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
        (controls.shown_at_some_offset())
            .filter(|description| {
                description.parent.is_none_or(|parent| {
                    !group_stops.contains(&parent) && !text_fields.contains(&parent)
                }) && (group_stops.contains(&description.id) || is_stop(description))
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

/// Whether `key` types text into what holds the text input, rather than being a shortcut or a key with no text that can
/// be typed.
pub fn types_text(key: &KeyEvent) -> bool {
    key.text.as_deref().is_some_and(can_be_typed)
        && !key.modifiers.contains(ModifierKey::Control)
        && !key.modifiers.contains(ModifierKey::Command)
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
        Role::Button | Role::MenuButton | Role::TextField | Role::Slider => enabled,
        Role::List | Role::Calendar | Role::TextArea => true,
        _ => false,
    }
}

fn parts_of(
    group: ControlId,
    all: &[ControlDescription],
) -> impl Iterator<Item = &ControlDescription> {
    all.iter()
        .filter(move |description| description.parent == Some(group))
}

fn holds_segments_alone(group: ControlId, all: &[ControlDescription]) -> bool {
    let mut parts = parts_of(group, all).peekable();
    parts.peek().is_some() && parts.all(|part| part.role == Role::Segment)
}

fn is_group_of_buttons(group: &ControlDescription, all: &[ControlDescription]) -> bool {
    if group.role != Role::Group {
        return false;
    }
    let mut parts = parts_of(group.id, all).peekable();
    parts.peek().is_some()
        && parts.all(|part| matches!(part.role, Role::Button | Role::Segment | Role::MenuButton))
}
