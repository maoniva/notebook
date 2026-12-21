use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Haptics, HostEventKind, Key, KeyEvent, KeyState, ModifierKey, Modifiers,
    NamedKey,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, KitApp, Role,
    View, button, column, leaf,
};

use crate::view_tree::at;
use crate::view_tree::logged_app::{
    DescribingLeaf, Log, Logged, Model, Values, focused, letter, log_view, press_control_tab,
    press_key, started, tab,
};
use crate::view_tree::sized;

const NOTEBOOK: ControlId = ControlId::new("notebook view", 0);
const TOOLBAR: ControlId = ControlId::new("toolbar", 0);
const BOLD: ControlId = ControlId::new("toolbar", 1);
const ITALIC: ControlId = ControlId::new("toolbar", 2);
const SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);
const SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
const NOTE_LIST: ControlId = ControlId::new("note list", 0);
const NOTE_ROW: ControlId = ControlId::new("note list", 7);
const SWITCHER: ControlId = ControlId::new("notebook switcher", 0);
const NEW_NOTE: ControlId = ControlId::new("new note", 0);

fn control(id: ControlId, parent: Option<ControlId>, role: Role) -> ControlDescription {
    ControlDescription {
        id,
        parent,
        role,
        label: format!("{} {}", id.control, id.part),
        value: None,
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0)),
        states: ControlStates::NONE,
        place_in_set: None,
        steps: None,
        problem: None,
    }
}

fn cut_to_no_height(description: ControlDescription) -> ControlDescription {
    ControlDescription {
        rect: Rect::new(description.rect.origin, Size::new(20.0, 0.0)),
        ..description
    }
}

fn all_of(controls: impl IntoIterator<Item = ControlDescription>) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    for control in controls {
        descriptions.push(control);
    }
    descriptions
}

fn new_note_disabled_once_something_is_logged(log: &Log) -> ControlDescriptions {
    let mut new_note = control(NEW_NOTE, None, Role::Button);
    new_note.states = ControlStates::NONE.with_if(ControlState::Disabled, !log.is_empty());
    all_of([
        control(TOOLBAR, None, Role::Group),
        control(BOLD, Some(TOOLBAR), Role::Button),
        control(SIDEBAR, None, Role::Group),
        control(SIDEBAR_BUTTON, Some(SIDEBAR), Role::Button),
        control(NOTE_LIST, Some(SIDEBAR), Role::List),
        control(NOTE_ROW, Some(NOTE_LIST), Role::ListRow),
        control(SWITCHER, Some(SIDEBAR), Role::MenuButton),
        new_note,
    ])
}

fn toolbar_with_controls_cut_to_no_height(_: &Log) -> ControlDescriptions {
    all_of([
        control(TOOLBAR, None, Role::Group),
        control(BOLD, Some(TOOLBAR), Role::Button),
        cut_to_no_height(control(ITALIC, Some(TOOLBAR), Role::Button)),
        cut_to_no_height(control(NEW_NOTE, None, Role::Button)),
    ])
}

fn text_area() -> View<Logged> {
    column(())
        .named(NOTEBOOK.control)
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notebook")
        .focused_at_start()
}

fn text_area_and(values: &Values, controls: fn(&Log) -> ControlDescriptions) -> View<Logged> {
    column((
        text_area(),
        leaf(
            "described",
            DescribingLeaf {
                log: values.log,
                controls,
            },
        )
        .style(sized(60.0, 20.0)),
        log_view(values),
    ))
    .named("root")
}

fn notebook(values: &Values) -> View<Logged> {
    text_area_and(values, new_note_disabled_once_something_is_logged)
}

fn notebook_with_controls_cut_to_no_height(values: &Values) -> View<Logged> {
    text_area_and(values, toolbar_with_controls_cut_to_no_height)
}

fn no_controls(values: &Values) -> View<Logged> {
    log_view(values)
}

fn group_of_buttons_as_the_main_control(_: &Values) -> View<Logged> {
    column((
        button("Bold")
            .named("bold")
            .style(sized(60.0, 20.0))
            .describe(Role::Button, "Bold")
            .on_press(Logged::Pressed("bold")),
        button("Italic")
            .named("italic")
            .style(sized(60.0, 20.0))
            .describe(Role::Button, "Italic")
            .on_press(Logged::Pressed("italic")),
    ))
    .named("root")
    .describe(Role::Group, "Root")
}

fn press_shift_tab(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: tab(),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Shift),
            text: None,
        }),
    ))
}

#[test]
fn tab_in_the_text_area_is_left_to_it_and_control_tab_leaves_it_for_the_next_stop() {
    let mut app = started(notebook, Haptics::NotPlayed);

    let on_tab = press_key(&mut app, 10, tab());
    let after_tab = focused(&app);
    let on_control_tab = press_control_tab(&mut app, 20);

    assert_eq!((on_tab, after_tab), (EventOutcome::Ignored, vec![NOTEBOOK]));
    assert_eq!(
        (on_control_tab, focused(&app)),
        (EventOutcome::Handled, vec![TOOLBAR])
    );
}

#[test]
fn tab_with_no_stop_to_move_to_is_not_taken() {
    let mut app = started(no_controls, Haptics::NotPlayed);

    assert_eq!(press_key(&mut app, 10, tab()), EventOutcome::Ignored);
}

#[test]
fn tab_goes_through_the_stops_in_order_a_group_of_buttons_as_one_and_round_to_the_first() {
    let mut app = started(notebook, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);
    let mut visited = focused(&app);

    for millis in [20, 30, 40, 50, 60] {
        press_key(&mut app, millis, tab());
        visited.extend(focused(&app));
    }

    assert_eq!(
        visited,
        [
            TOOLBAR,
            SIDEBAR_BUTTON,
            NOTE_LIST,
            SWITCHER,
            NEW_NOTE,
            NOTEBOOK
        ]
    );
}

#[test]
fn shift_tab_goes_back_and_a_disabled_button_is_no_stop() {
    let mut app = started(notebook, Haptics::NotPlayed);
    press_key(&mut app, 10, letter("n"));
    for millis in [20, 30, 40, 50] {
        press_control_tab(&mut app, millis);
    }
    let on_switcher = focused(&app);

    press_key(&mut app, 60, tab());
    let past_the_disabled_button = focused(&app);
    press_control_tab(&mut app, 70);
    press_key(&mut app, 80, tab());
    press_key(&mut app, 90, tab());
    let on_note_list = focused(&app);
    press_shift_tab(&mut app, 100);

    assert_eq!(
        [
            on_switcher,
            past_the_disabled_button,
            on_note_list,
            focused(&app)
        ],
        [[SWITCHER], [NOTEBOOK], [NOTE_LIST], [SIDEBAR_BUTTON]]
    );
}

#[test]
fn a_control_cut_to_no_height_is_no_stop_for_tab_nor_inside_its_group() {
    let mut app = started(notebook_with_controls_cut_to_no_height, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);

    let mut visited = Vec::new();
    for (millis, key) in [
        (20, Key::Named(NamedKey::ArrowRight)),
        (30, Key::Named(NamedKey::ArrowRight)),
        (40, tab()),
    ] {
        assert_eq!(press_key(&mut app, millis, key), EventOutcome::Handled);
        visited.extend(focused(&app));
    }

    assert_eq!(visited, [BOLD, BOLD, NOTEBOOK]);
}

#[test]
fn a_focused_control_that_is_disabled_gives_the_focus_to_the_control_focused_at_start() {
    let mut app = started(notebook, Haptics::NotPlayed);
    for millis in [10, 20, 30, 40, 50] {
        press_control_tab(&mut app, millis);
    }
    let on_new_note = focused(&app);

    press_key(&mut app, 60, letter("n"));
    press_key(&mut app, 70, letter("x"));

    assert_eq!([on_new_note, focused(&app)], [[NEW_NOTE], [NOTEBOOK]]);
}

#[test]
fn an_arrow_key_on_a_group_of_buttons_that_is_the_main_control_leaves_the_focus_there() {
    let mut app = started(group_of_buttons_as_the_main_control, Haptics::NotPlayed);

    press_key(&mut app, 10, Key::Named(NamedKey::ArrowRight));
    let after_the_arrow = focused(&app);
    press_key(&mut app, 20, tab());

    assert_eq!(
        [after_the_arrow, focused(&app)],
        [[ControlId::new("root", 0)]; 2]
    );
}
