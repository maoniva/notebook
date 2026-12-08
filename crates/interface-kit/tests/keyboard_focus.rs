use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, FocusCause,
    KeyboardFocus, Role,
};

const NOTEBOOK: ControlId = ControlId::new("notebook view", 0);
const TOOLBAR: ControlId = ControlId::new("toolbar", 0);
const BOLD: ControlId = ControlId::new("toolbar", 1);
const SIDEBAR: ControlId = ControlId::new("notes sidebar", 0);
const SIDEBAR_BUTTON: ControlId = ControlId::new("notes sidebar button", 0);
const NOTE_LIST: ControlId = ControlId::new("note list", 0);
const SWITCHER: ControlId = ControlId::new("notebook switcher", 0);
const NEW_NOTE: ControlId = ControlId::new("new note", 0);

fn control(
    id: ControlId,
    parent: Option<ControlId>,
    role: Role,
    states: ControlStates,
) -> ControlDescription {
    ControlDescription {
        id,
        parent,
        role,
        label: format!("{} {}", id.control, id.part),
        value: None,
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(20.0, 20.0)),
        states,
        place_in_set: None,
        problem: None,
    }
}

fn app_controls(new_note: ControlStates) -> ControlDescriptions {
    let mut controls = ControlDescriptions::default();
    for description in [
        control(NOTEBOOK, None, Role::TextArea, ControlStates::NONE),
        control(TOOLBAR, None, Role::Group, ControlStates::NONE),
        control(BOLD, Some(TOOLBAR), Role::Button, ControlStates::NONE),
        control(SIDEBAR, None, Role::Group, ControlStates::NONE),
        control(
            SIDEBAR_BUTTON,
            Some(SIDEBAR),
            Role::Button,
            ControlStates::NONE,
        ),
        control(NOTE_LIST, Some(SIDEBAR), Role::List, ControlStates::NONE),
        control(
            ControlId::new("note list", 7),
            Some(NOTE_LIST),
            Role::ListRow,
            ControlStates::NONE,
        ),
        control(
            SWITCHER,
            Some(SIDEBAR),
            Role::MenuButton,
            ControlStates::NONE,
        ),
        control(NEW_NOTE, None, Role::Button, new_note),
    ] {
        controls.push(description);
    }
    controls
}

const fn key(named: NamedKey, modifiers: Modifiers) -> KeyEvent {
    KeyEvent {
        key: Key::Named(named),
        state: KeyState::Pressed,
        repeat: false,
        modifiers,
        text: None,
    }
}

const fn tab() -> KeyEvent {
    key(NamedKey::Tab, Modifiers::NONE)
}

const fn control_tab() -> KeyEvent {
    key(NamedKey::Tab, Modifiers::NONE.with(ModifierKey::Control))
}

const fn shift_tab() -> KeyEvent {
    key(NamedKey::Tab, Modifiers::NONE.with(ModifierKey::Shift))
}

#[test]
fn the_focus_starts_on_the_main_control() {
    let focus = KeyboardFocus::new(NOTEBOOK);
    assert_eq!(focus.focused(), NOTEBOOK);
}

#[test]
fn tab_in_the_text_area_is_left_to_it_and_control_tab_leaves_it_for_the_next_stop() {
    let controls = app_controls(ControlStates::NONE);
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    assert!(!focus.handle_key(&tab(), &controls));
    assert_eq!(focus.focused(), NOTEBOOK);
    assert!(focus.handle_key(&control_tab(), &controls));
    assert_eq!(focus.focused(), TOOLBAR);
    assert!(focus.ring_shows());
}

#[test]
fn tab_moves_the_focus_from_a_main_control_that_is_not_described_as_from_any_control_but_the_text_area()
 {
    let mut controls = ControlDescriptions::default();
    controls.push(control(NEW_NOTE, None, Role::Button, ControlStates::NONE));
    let mut focus = KeyboardFocus::new(ControlId::new("root", 0));
    assert!(focus.handle_key(&tab(), &controls));
    assert_eq!(focus.focused(), NEW_NOTE);
}

#[test]
fn tab_with_no_stop_to_move_to_is_not_taken() {
    let mut focus = KeyboardFocus::new(ControlId::new("root", 0));
    assert!(!focus.handle_key(&tab(), &ControlDescriptions::default()));
}

#[test]
fn tab_goes_through_the_stops_in_order_a_group_of_buttons_as_one_and_round_to_the_first() {
    let controls = app_controls(ControlStates::NONE);
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.handle_key(&control_tab(), &controls);
    let mut visited = vec![focus.focused()];
    for _ in 0..5 {
        assert!(focus.handle_key(&tab(), &controls));
        visited.push(focus.focused());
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
    let controls = app_controls(ControlStates::NONE.with(ControlState::Disabled));
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.move_to(SWITCHER, FocusCause::Pointer);
    assert!(focus.handle_key(&tab(), &controls));
    assert_eq!(focus.focused(), NOTEBOOK);
    focus.move_to(SWITCHER, FocusCause::Key);
    assert!(focus.handle_key(&shift_tab(), &controls));
    assert_eq!(focus.focused(), NOTE_LIST);
}

fn cut_to_no_height(description: ControlDescription) -> ControlDescription {
    ControlDescription {
        rect: Rect::new(description.rect.origin, Size::new(20.0, 0.0)),
        ..description
    }
}

#[test]
fn a_control_cut_to_no_height_is_no_stop_for_tab_nor_inside_its_group() {
    let italic = ControlId::new("toolbar", 2);
    let mut controls = ControlDescriptions::default();
    for description in [
        control(NOTEBOOK, None, Role::TextArea, ControlStates::NONE),
        control(TOOLBAR, None, Role::Group, ControlStates::NONE),
        control(BOLD, Some(TOOLBAR), Role::Button, ControlStates::NONE),
        cut_to_no_height(control(
            italic,
            Some(TOOLBAR),
            Role::Button,
            ControlStates::NONE,
        )),
        cut_to_no_height(control(NEW_NOTE, None, Role::Button, ControlStates::NONE)),
    ] {
        controls.push(description);
    }
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.move_to(BOLD, FocusCause::Key);

    assert!(focus.handle_key(&key(NamedKey::ArrowRight, Modifiers::NONE), &controls));
    let after_right = focus.focused();
    assert!(focus.handle_key(&tab(), &controls));

    assert_eq!((after_right, focus.focused()), (BOLD, NOTEBOOK));
}

#[test]
fn escape_on_a_control_gives_the_focus_back_to_the_main_control() {
    let controls = app_controls(ControlStates::NONE);
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    assert!(!focus.handle_key(&key(NamedKey::Escape, Modifiers::NONE), &controls));
    focus.move_to(NOTE_LIST, FocusCause::Key);
    assert!(focus.handle_key(&key(NamedKey::Escape, Modifiers::NONE), &controls));
    assert_eq!(focus.focused(), NOTEBOOK);
}

#[test]
fn a_press_of_the_pointer_stops_drawing_the_focus_and_leaves_it_where_it_is() {
    let controls = app_controls(ControlStates::NONE);
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.handle_key(&control_tab(), &controls);
    assert!(focus.ring_shows());
    focus.pointer_pressed();
    assert!(!focus.ring_shows());
    assert_eq!(focus.focused(), TOOLBAR);
}

#[test]
fn a_focused_control_that_is_gone_or_disabled_gives_the_focus_to_the_main_control() {
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.move_to(NEW_NOTE, FocusCause::Key);
    focus.keep_among(&app_controls(ControlStates::NONE));
    assert_eq!(focus.focused(), NEW_NOTE);
    focus.keep_among(&app_controls(
        ControlStates::NONE.with(ControlState::Disabled),
    ));
    assert_eq!(focus.focused(), NOTEBOOK);
    focus.move_to(TOOLBAR, FocusCause::Key);
    focus.keep_among(&ControlDescriptions::default());
    assert_eq!(focus.focused(), NOTEBOOK);
}

#[test]
fn a_dialog_keeps_the_focus_among_its_controls_and_gives_it_back_when_it_closes() {
    let dialog = ControlId::new("dialog", 0);
    let cancel = ControlId::new("dialog", 1);
    let delete = ControlId::new("dialog", 2);
    let mut controls = app_controls(ControlStates::NONE);
    for description in [
        control(
            dialog,
            None,
            Role::Dialog,
            ControlStates::NONE.with(ControlState::Modal),
        ),
        control(cancel, Some(dialog), Role::Button, ControlStates::NONE),
        control(delete, Some(dialog), Role::Button, ControlStates::NONE),
    ] {
        controls.push(description);
    }
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    focus.move_to(SWITCHER, FocusCause::Key);
    focus.enter(dialog, cancel);
    assert_eq!(focus.focused(), cancel);
    assert!(focus.ring_shows());
    focus.handle_key(&tab(), &controls);
    assert_eq!(focus.focused(), delete);
    focus.handle_key(&tab(), &controls);
    assert_eq!(focus.focused(), cancel);
    assert!(!focus.handle_key(&key(NamedKey::Escape, Modifiers::NONE), &controls));
    focus.leave(dialog);
    assert_eq!(focus.focused(), SWITCHER);
}

#[test]
fn on_the_main_control_only_tab_may_move_the_focus_and_on_another_any_pressed_key_may() {
    let letter = KeyEvent {
        key: Key::Character("a".to_owned()),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: Some("a".to_owned()),
    };
    let escape = key(NamedKey::Escape, Modifiers::NONE);
    let left = key(NamedKey::ArrowLeft, Modifiers::NONE);
    let mut focus = KeyboardFocus::new(NOTEBOOK);
    let on_the_main_control =
        [&letter, &escape, &left, &tab(), &control_tab()].map(|key| focus.may_move_on(key));
    focus.move_to(SWITCHER, FocusCause::Key);
    let on_another =
        [&letter, &escape, &left, &tab(), &control_tab()].map(|key| focus.may_move_on(key));

    assert_eq!(
        (on_the_main_control, on_another),
        (
            [false, false, false, true, true],
            [true, true, true, true, true]
        )
    );
}
