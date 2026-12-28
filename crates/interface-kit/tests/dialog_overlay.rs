use std::cell::RefCell;

use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostState, InputOffset, Key, KeyEvent,
    KeyState, ModifierKey, Modifiers, NamedKey, PointerPhase,
};
use interface_kit::{
    ControlId, DialogAnswer, DialogBody, DialogButton, DialogButtonKind, DialogContent,
    DialogEvents, KitApp, KitParts, View, column, dialog, leaf,
};
use reactive_values::{Reactive, derived, set_time_limit_clock};

use crate::leaf_platform_events::{PlatformTaker, TAKEN};
use crate::support::{finger_event_of, press_key_with_text};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Answered(u32),
}

#[derive(Debug)]
struct Model;

#[derive(Clone, Copy, Debug)]
struct RenameDialogProps;

#[derive(Clone, Copy, Debug)]
struct Values {
    shown: Reactive<bool>,
}

const fn apply(model: Model, _: Action) -> Model {
    model
}

thread_local! {
    static LEFT_UNDER_THE_DIALOG: RefCell<Vec<HostEventKind>> = const { RefCell::new(Vec::new()) };
}

fn left_under_the_dialog(_: &Model, event: &HostEvent) -> Option<Action> {
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().push(event.kind.clone()));
    None
}

fn rename_dialog(_: RenameDialogProps) -> View<Action> {
    dialog_with_body(|| DialogBody::Nothing)
}

fn rename_field_dialog(_: RenameDialogProps) -> View<Action> {
    dialog_with_body(|| DialogBody::TextField {
        text: "Milk".to_owned(),
        placeholder: "Name".to_owned(),
        label: "Name".to_owned(),
    })
}

const START_OF_MILK: Point = Point::new(131.0, 134.0);
const END_OF_MILK: Point = Point::new(155.0, 134.0);
const BESIDE_THE_DIALOG: Point = Point::new(10.0, 10.0);

fn dialog_with_body(body: fn() -> DialogBody) -> View<Action> {
    rename_dialog_of(body, |answer| Action::Answered(answer.button))
}

fn rename_dialog_of<A: Clone + 'static>(
    body: fn() -> DialogBody,
    answered: fn(DialogAnswer) -> A,
) -> View<A> {
    let content = derived("rename dialog content", move || DialogContent {
        id: ControlId::new("rename dialog", 0),
        title: "Rename".to_owned(),
        message: None,
        body: body(),
        buttons: vec![DialogButton {
            key: 1,
            label: "Cancel".to_owned(),
            kind: DialogButtonKind::Cancel,
        }],
    });
    dialog(content, DialogEvents { answered })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MappedAction {
    Answered(u32),
}

fn dialog_behind_a_boundary(_: RenameDialogProps) -> View<Action> {
    rename_dialog_of(
        || DialogBody::Nothing,
        |answer| MappedAction::Answered(answer.button),
    )
    .map_actions(|MappedAction::Answered(button)| Action::Answered(button))
}

fn root_with_dialog_behind_a_boundary(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.shown,
        "rename dialog",
        RenameDialogProps,
        dialog_behind_a_boundary,
    )
}

fn root(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.shown,
        "rename dialog",
        RenameDialogProps,
        rename_dialog,
    )
}

fn root_with_field_dialog(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.shown,
        "rename dialog",
        RenameDialogProps,
        rename_field_dialog,
    )
}

fn own_input_holder_under_a_field_dialog(values: &Values) -> View<Action> {
    column((leaf(
        "platform taker",
        PlatformTaker::holding_own_text_input(),
    ),))
    .named("root")
    .overlay(
        values.shown,
        "rename dialog",
        RenameDialogProps,
        rename_field_dialog,
    )
}

fn started() -> KitApp<Model, Values, Action> {
    started_with(root)
}

fn started_with(root: fn(&Values) -> View<Action>) -> KitApp<Model, Values, Action> {
    started_on(state(Size::new(500.0, 300.0), 1.0), root)
}

fn started_on(host: HostState, root: fn(&Values) -> View<Action>) -> KitApp<Model, Values, Action> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model,
        make_values: |_: &Model| Values {
            shown: Reactive::new("dialog shown", true),
        },
        stamp_values: |_: &Model, _: &Values| {},
        root,
        apply,
        other_events: left_under_the_dialog,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host)));
    app.draw_frame(frame_at(0));
    app
}

#[test]
fn a_dialog_settles_the_platform_s_paste_control_and_edit_menu_and_leaves_nothing_under_it() {
    let mut app = started();
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().clear());

    let pasted = app.handle_event(at(10, HostEventKind::PlatformPasteControlPressed));
    let edit_menu = app.handle_event(at(
        20,
        HostEventKind::EditMenuWanted {
            after_tap_in_place: false,
        },
    ));

    assert_eq!(
        (pasted, edit_menu),
        (EventOutcome::Handled, EventOutcome::Handled)
    );
    assert_eq!(
        LEFT_UNDER_THE_DIALOG.with(|left| left.borrow().clone()),
        Vec::new()
    );
}

fn events_that_pass_a_dialog() -> Vec<HostEventKind> {
    vec![
        HostEventKind::MenuBarItemChosen {
            action: "new note".to_owned(),
        },
        HostEventKind::PlatformSelectionDragStarted,
        HostEventKind::PlatformSelectionDragEnded,
        HostEventKind::KeyboardCaretFloatStarted,
        HostEventKind::KeyboardCaretFloatEnded,
    ]
}

#[test]
fn a_dialog_with_a_field_leaves_the_menu_bar_s_choices_the_selection_drag_and_the_caret_float_to_the_app_under_it()
 {
    let mut app = started_with(root_with_field_dialog);
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().clear());
    let passing = events_that_pass_a_dialog();

    let outcomes: Vec<EventOutcome> = passing
        .iter()
        .zip(10..)
        .map(|(kind, millis)| app.handle_event(at(millis, kind.clone())))
        .collect();

    assert_eq!(outcomes, vec![EventOutcome::Ignored; 5]);
    assert_eq!(
        LEFT_UNDER_THE_DIALOG.with(|left| left.borrow().clone()),
        passing
    );
}

#[test]
fn the_leaf_under_a_dialog_with_a_field_that_holds_its_own_text_input_takes_the_menu_bar_s_choices_the_selection_drag_and_the_caret_float()
 {
    let mut app = started_with(own_input_holder_under_a_field_dialog);
    TAKEN.with_borrow_mut(Vec::clear);
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().clear());

    let outcomes: Vec<EventOutcome> = events_that_pass_a_dialog()
        .into_iter()
        .zip(10..)
        .map(|(kind, millis)| app.handle_event(at(millis, kind)))
        .collect();

    assert_eq!(outcomes, vec![EventOutcome::Handled; 5]);
    assert_eq!(TAKEN.with_borrow(Clone::clone), events_that_pass_a_dialog());
    assert_eq!(
        LEFT_UNDER_THE_DIALOG.with(|left| left.borrow().clone()),
        Vec::new()
    );
}

#[test]
fn a_dialog_with_a_field_settles_the_platform_s_paste_control_and_edit_menu_before_the_leaf_under_it()
 {
    let mut app = started_with(own_input_holder_under_a_field_dialog);
    TAKEN.with_borrow_mut(Vec::clear);

    let pasted = app.handle_event(at(10, HostEventKind::PlatformPasteControlPressed));
    let edit_menu = app.handle_event(at(
        20,
        HostEventKind::EditMenuWanted {
            after_tap_in_place: false,
        },
    ));

    assert_eq!(
        (pasted, edit_menu),
        (EventOutcome::Handled, EventOutcome::Handled)
    );
    assert!(TAKEN.with_borrow(Vec::is_empty));
}

#[test]
fn what_a_dialog_dims_around_its_panel_is_bare_paper_and_the_panel_is_not() {
    let app = started();

    assert!(app.is_bare_paper(Point::new(5.0, 5.0)));
    assert!(!app.is_bare_paper(Point::new(250.0, 150.0)));
}

#[test]
fn a_dialog_behind_a_boundary_is_modal() {
    assert_a_key_reaches_nothing_under_the_dialog(root_with_dialog_behind_a_boundary);
}

#[test]
fn a_key_with_a_dialog_s_field_focused_reaches_nothing_under_it_not_even_the_app_s_other_events() {
    assert_a_key_reaches_nothing_under_the_dialog(root_with_field_dialog);
}

#[test]
fn a_dialog_lets_past_its_field_only_a_key_whose_text_can_be_typed() {
    let alt = Modifiers::NONE.with(ModifierKey::Alt);

    assert_eq!(
        press_with_text_in_the_field(Key::Character("a".to_owned()), "å", alt),
        EventOutcome::Ignored
    );
    for (key, control_character) in [
        (NamedKey::Backspace, "\u{8}"),
        (NamedKey::Enter, "\r"),
        (NamedKey::Delete, "\u{7f}"),
    ] {
        assert_eq!(
            press_with_text_in_the_field(Key::Named(key), control_character, alt),
            EventOutcome::Handled,
            "{key:?} held with Alt"
        );
    }
}

fn press_with_text_in_the_field(key: Key, text: &str, modifiers: Modifiers) -> EventOutcome {
    let mut app = started_with(root_with_field_dialog);
    press_key_with_text(&mut app, 10, key, text, modifiers)
}

fn assert_a_key_reaches_nothing_under_the_dialog(root: fn(&Values) -> View<Action>) {
    let mut app = started_with(root);
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().clear());

    let outcome = app.handle_event(at(
        10,
        HostEventKind::Key(KeyEvent {
            key: Key::Character("n".to_owned()),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Command),
            text: None,
        }),
    ));

    assert_eq!(outcome, EventOutcome::Handled);
    assert_eq!(
        LEFT_UNDER_THE_DIALOG.with(|left| left.borrow().clone()),
        Vec::new()
    );
}

#[test]
fn a_finger_on_the_text_of_a_dialogs_field_is_left_to_the_platform_that_runs_the_gestures() {
    let mut host = state(Size::new(500.0, 300.0), 1.0);
    host.abilities.handles_selection_gestures = true;
    let mut app = started_on(host, root_with_field_dialog);
    LEFT_UNDER_THE_DIALOG.with(|left| left.borrow_mut().clear());
    let mut finger = |millis, phase, point: Point| {
        app.handle_event(at(
            millis,
            HostEventKind::Pointer(finger_event_of(1, phase, point.x, point.y)),
        ))
    };

    finger(10, PointerPhase::Down, END_OF_MILK);
    let moved = finger(20, PointerPhase::Move, START_OF_MILK);
    finger(30, PointerPhase::Up, START_OF_MILK);
    finger(1000, PointerPhase::Down, BESIDE_THE_DIALOG);
    let moved_beside = finger(1010, PointerPhase::Move, START_OF_MILK);

    let selection = app
        .text_input()
        .expect("the dialog's field has the focus")
        .selection();
    assert_eq!(
        (moved, moved_beside),
        (EventOutcome::Ignored, EventOutcome::Handled)
    );
    assert_eq!(
        (selection.anchor, selection.head),
        (InputOffset(0), InputOffset(4))
    );
    assert_eq!(
        [END_OF_MILK, BESIDE_THE_DIALOG].map(|point| app.hit_kind(point)),
        [HitKind::SelectionHandle, HitKind::Control]
    );
    assert_eq!(
        LEFT_UNDER_THE_DIALOG.with(|left| left.borrow().clone()),
        Vec::new()
    );
}

#[test]
fn each_finger_on_the_text_of_a_dialogs_field_is_left_to_the_platform_until_it_lifts_or_is_cancelled()
 {
    let mut host = state(Size::new(500.0, 300.0), 1.0);
    host.abilities.handles_selection_gestures = true;
    let mut app = started_on(host, root_with_field_dialog);
    let mut finger = |pointer_id, millis, phase, point: Point| {
        app.handle_event(at(
            millis,
            HostEventKind::Pointer(finger_event_of(pointer_id, phase, point.x, point.y)),
        ))
    };

    finger(1, 10, PointerPhase::Down, END_OF_MILK);
    finger(2, 20, PointerPhase::Down, START_OF_MILK);
    let both_down = [
        finger(1, 30, PointerPhase::Move, START_OF_MILK),
        finger(2, 40, PointerPhase::Move, END_OF_MILK),
    ];
    let cancelled = finger(1, 50, PointerPhase::Cancel, START_OF_MILK);
    let one_left = [
        finger(1, 60, PointerPhase::Move, END_OF_MILK),
        finger(2, 70, PointerPhase::Move, START_OF_MILK),
    ];

    assert_eq!(both_down, [EventOutcome::Ignored, EventOutcome::Ignored]);
    assert_eq!(cancelled, EventOutcome::Ignored);
    assert_eq!(one_left, [EventOutcome::Handled, EventOutcome::Ignored]);
}
