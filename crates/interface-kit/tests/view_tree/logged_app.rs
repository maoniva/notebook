use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Rect, Size};
use host_contract::ModifierKey;
use host_contract::{
    App, EventOutcome, Haptics, HostEvent, HostEventKind, HostTime, Key, KeyEvent, KeyState,
    Modifiers, NamedKey,
};
use interface_kit::{
    ControlDescriptions, ControlId, ControlState, DescribesControls, DrawContext, KitApp, KitParts,
    Leaf, Role, Style, TextFieldEvents, TextFieldLook, TextFieldShape, View, button, column, leaf,
    text_field,
};
use reactive_values::{Reactive, Readable, set_time_limit_clock};

use super::{at, frame_at, never_kept, sized, state, stopped_clock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Logged {
    Pressed(&'static str),
    Key(&'static str),
    Field(&'static str),
    App,
    Pasted(String),
    Scrolled(&'static str),
    Reply,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log(Vec<Logged>);

impl Log {
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub fn holds(&self, logged: &Logged) -> bool {
        self.0.contains(logged)
    }

    /// Whether the app's own key was pressed an even number of times, as when it never was.
    pub fn app_key_was_pressed_an_even_number_of_times(&self) -> bool {
        self.0
            .iter()
            .filter(|logged| **logged == Logged::App)
            .count()
            .is_multiple_of(2)
    }

    /// Whether the button logged as `opened` was pressed since the action logged as `closed`, if either was.
    pub fn pressed_since(&self, opened: &'static str, closed: &'static str) -> bool {
        let last = |pressed| {
            self.0
                .iter()
                .rposition(|logged| *logged == Logged::Pressed(pressed))
        };
        last(opened) > last(closed)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub log: Log,
}

#[derive(Clone, Copy)]
pub struct Values {
    pub log: Reactive<Log>,
}

/// Describes the controls a plain function gives of the log, in its own coordinates.
pub struct DescribingLeaf {
    pub log: Reactive<Log>,
    pub controls: fn(&Log) -> ControlDescriptions,
}

impl Leaf<Logged> for DescribingLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        descriptions.append(self.log.with(self.controls));
    }
}

struct NeverStillOnceClosed {
    closed: Cell<bool>,
}

impl Leaf<Logged> for NeverStillOnceClosed {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn close(&self, _: HostTime) {
        self.closed.set(true);
    }

    fn is_still(&self) -> bool {
        !self.closed.get()
    }
}

/// A view whose leaf keeps the overlay around it mounted for good once it is told to close.
pub fn slow_to_go() -> View<Logged> {
    leaf(
        "slow",
        NeverStillOnceClosed {
            closed: Cell::new(false),
        },
    )
}

/// A button named, labelled and described as `name`, whose press is logged as `pressed`.
pub fn described_button(name: &'static str, pressed: &'static str, style: Style) -> View<Logged> {
    button(name)
        .named(name)
        .style(style)
        .describe(Role::Button, name)
        .on_press(Logged::Pressed(pressed))
}

fn make_values(model: &Model) -> Values {
    Values {
        log: Reactive::new("log", model.log.clone()),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.log.set(model.log.clone());
}

fn apply(mut model: Model, action: Logged) -> Model {
    model.log.0.push(action);
    model
}

fn app_keys(_: &Model, event: &HostEvent) -> Option<Logged> {
    match &event.kind {
        HostEventKind::Key(key) if key.key == Key::Character("n".to_owned()) => Some(Logged::App),
        HostEventKind::ServiceReply { .. } => Some(Logged::Reply),
        _ => None,
    }
}

pub fn started(
    root: fn(&Values) -> View<Logged>,
    haptics: Haptics,
) -> KitApp<Model, Values, Logged> {
    started_keeping_the_last_frame_when(root, haptics, never_kept)
}

pub fn started_with_window_focus(
    root: fn(&Values) -> View<Logged>,
) -> KitApp<Model, Values, Logged> {
    let mut app = started(root, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::WindowFocus(true)));
    app
}

pub fn started_keeping_the_last_frame_when(
    root: fn(&Values) -> View<Logged>,
    haptics: Haptics,
    keeps_last_frame: fn(&Model) -> bool,
) -> KitApp<Model, Values, Logged> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model::default(),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: app_keys,
        keeps_last_frame,
    });
    let mut host_state = state(Size::new(400.0, 300.0), 1.0);
    host_state.abilities.haptics = haptics;
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app.draw_frame(frame_at(0));
    app
}

const fn key_event(key: Key, modifiers: Modifiers) -> KeyEvent {
    KeyEvent {
        key,
        state: KeyState::Pressed,
        repeat: false,
        modifiers,
        text: None,
    }
}

pub fn press_key(app: &mut KitApp<Model, Values, Logged>, millis: u64, key: Key) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Key(key_event(key, Modifiers::NONE)),
    ))
}

pub fn press_control_tab(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Key(key_event(tab(), Modifiers::NONE.with(ModifierKey::Control))),
    ))
}

pub fn press_shift_tab(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Key(key_event(tab(), Modifiers::NONE.with(ModifierKey::Shift))),
    ))
}

pub fn focused(app: &KitApp<Model, Values, Logged>) -> Vec<ControlId> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.id)
        .collect()
}

/// Where the frame describes `control`, in the app area.
pub fn place_of(app: &KitApp<Model, Values, Logged>, control: ControlId) -> Rect {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == control)
        .expect("the control is described")
        .rect
}

pub fn letter(letter: &str) -> Key {
    Key::Character(letter.to_owned())
}

pub const fn tab() -> Key {
    Key::Named(NamedKey::Tab)
}

fn log_words(log: &Log) -> String {
    if log.0.is_empty() {
        return "nothing".to_owned();
    }
    log.0
        .iter()
        .map(|logged| format!("{logged:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn rounded_field(name: &'static str, label: &'static str) -> View<Logged> {
    text_field(
        name,
        label,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |_| Logged::App,
            finished: |_| Logged::App,
        },
    )
}

pub fn log_view(values: &Values) -> View<Logged> {
    column(())
        .named("log")
        .style(sized(10.0, 10.0))
        .describe(Role::Text, values.log.map(log_words))
}

pub fn logged(app: &KitApp<Model, Values, Logged>) -> String {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.id == ControlId::new("log", 0))
        .expect("the log is described")
        .label
        .clone()
}

pub const BUTTON: Style = sized(60.0, 20.0);
