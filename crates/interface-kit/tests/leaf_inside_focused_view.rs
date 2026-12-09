use std::cell::{Cell, RefCell};

use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    App, EventOutcome, Haptics, HostEventKind, Key, KeyEvent, NamedKey, TextCommand, TextDirection,
    TextUnit,
};
use interface_kit::{
    DrawContext, KitApp, Leaf, LeafContext, Role, View, ViewsSeen, button, column, leaf,
};

use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, letter, log_view, logged, press_control_tab, press_key, started,
    tab,
};
use crate::view_tree::{at, sized};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Taken {
    Key(Key),
    Command(TextCommand),
}

thread_local! {
    static TAKEN: RefCell<Vec<Taken>> = const { RefCell::new(Vec::new()) };
    static RING_SHOWS: Cell<Option<bool>> = const { Cell::new(None) };
}

struct KeyTaker;

impl Leaf<Logged> for KeyTaker {
    fn measure(&self) -> Size {
        Size::new(100.0, 60.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn key(&self, key: &KeyEvent, _: &mut LeafContext<'_, Logged>) -> EventOutcome {
        if key.key == letter("n") {
            return EventOutcome::Ignored;
        }
        TAKEN.with_borrow_mut(|taken| taken.push(Taken::Key(key.key.clone())));
        EventOutcome::Handled
    }

    fn text_command(&self, command: TextCommand, _: &mut LeafContext<'_, Logged>) -> EventOutcome {
        TAKEN.with_borrow_mut(|taken| taken.push(Taken::Command(command)));
        EventOutcome::Handled
    }

    fn follows_views(&self) -> bool {
        true
    }

    fn follow_views(&self, views: &ViewsSeen) {
        RING_SHOWS.with(|shows| shows.set(Some(views.focus.ring_shows)));
    }
}

fn taker_in_a_focused_text_area_beside_a_button(values: &Values) -> View<Logged> {
    column((
        column((column((leaf("key taker", KeyTaker),)),))
            .named("text area")
            .describe(Role::TextArea, "Notes")
            .focused_at_start()
            .style(sized(100.0, 60.0)),
        button("Press")
            .named("the button")
            .style(BUTTON)
            .describe(Role::Button, "Press")
            .on_press(Logged::Pressed("the button")),
        log_view(values),
    ))
}

fn taken() -> Vec<Taken> {
    TAKEN.with_borrow(Clone::clone)
}

fn started_with_the_taker() -> KitApp<Model, Values, Logged> {
    TAKEN.with_borrow_mut(Vec::clear);
    RING_SHOWS.with(|shows| shows.set(None));
    started(
        taker_in_a_focused_text_area_beside_a_button,
        Haptics::NotPlayed,
    )
}

const DELETE_BACKWARD: TextCommand = TextCommand::Delete {
    direction: TextDirection::Backward,
    unit: TextUnit::Character,
};

#[test]
fn a_key_on_a_focused_view_without_a_leaf_reaches_the_leaf_inside_it() {
    let mut app = started_with_the_taker();

    let outcome = press_key(&mut app, 10, letter("x"));

    assert_eq!(
        (outcome, taken()),
        (EventOutcome::Handled, vec![Taken::Key(letter("x"))])
    );
}

#[test]
fn a_key_the_leaf_inside_the_focused_view_takes_leaves_the_focus_undrawn() {
    let mut app = started_with_the_taker();

    press_key(&mut app, 10, letter("x"));

    assert_eq!(RING_SHOWS.with(Cell::get), Some(false));
}

#[test]
fn a_text_command_on_a_focused_view_without_a_leaf_reaches_the_leaf_inside_it() {
    let mut app = started_with_the_taker();

    let outcome = app.handle_event(at(10, HostEventKind::TextCommand(DELETE_BACKWARD)));

    assert_eq!(
        (outcome, taken()),
        (EventOutcome::Handled, vec![Taken::Command(DELETE_BACKWARD)])
    );
}

#[test]
fn a_key_the_leaf_inside_the_focused_view_leaves_goes_on_to_the_app_s_other_events() {
    let mut app = started_with_the_taker();

    let outcome = press_key(&mut app, 10, letter("n"));

    assert_eq!(
        (outcome, logged(&app), taken()),
        (EventOutcome::Handled, "App".to_owned(), Vec::new())
    );
}

#[test]
fn the_leaf_inside_a_view_the_focus_left_takes_neither_keys_nor_text_commands() {
    let mut app = started_with_the_taker();
    press_control_tab(&mut app, 10);

    press_key(&mut app, 20, letter("x"));
    app.handle_event(at(30, HostEventKind::TextCommand(DELETE_BACKWARD)));

    assert_eq!(taken(), Vec::new());
}

#[test]
fn tab_on_a_focused_text_area_reaches_the_leaf_inside_it() {
    let mut app = started_with_the_taker();

    press_key(&mut app, 10, tab());

    assert_eq!(taken(), vec![Taken::Key(Key::Named(NamedKey::Tab))]);
}
