use geometry::Size;
use host_contract::ModifierKey;
use host_contract::{
    App, EventOutcome, Haptics, HostEvent, HostEventKind, Key, KeyEvent, KeyState, Modifiers,
    NamedKey,
};
use interface_kit::{
    ControlId, ControlState, DescribesControls, KitApp, KitParts, Role, Style, View, column,
};
use reactive_values::{Reactive, set_time_limit_clock};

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
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    log: Log,
}

#[derive(Clone, Copy)]
pub struct Values {
    pub log: Reactive<Log>,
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
    started_with(root, haptics, never_kept)
}

#[cfg(feature = "part-timing")]
const fn kept_once_logged(model: &Model) -> bool {
    !model.log.is_empty()
}

#[cfg(feature = "part-timing")]
pub fn started_keeping_the_last_frame_once_logged(
    root: fn(&Values) -> View<Logged>,
) -> KitApp<Model, Values, Logged> {
    started_with(root, Haptics::NotPlayed, kept_once_logged)
}

fn started_with(
    root: fn(&Values) -> View<Logged>,
    haptics: Haptics,
    keeps_last_frame: fn(&Model) -> bool,
) -> KitApp<Model, Values, Logged> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_on_a_thread_timed_by_its_work(KitParts {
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

pub fn focused(app: &KitApp<Model, Values, Logged>) -> Vec<ControlId> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.id)
        .collect()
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
