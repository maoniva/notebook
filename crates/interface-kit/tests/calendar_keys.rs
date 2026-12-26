use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, HostEventKind, Key, KeyEvent, KeyState, ModifierKey, Modifiers, NamedKey,
};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarEvents, CalendarShown, CalendarWords, ControlId,
    ControlState, DescribesControls, KitApp, KitParts, Role, View, Weekday, calendar, column,
};
use reactive_values::{Reactive, derived, set_time_limit_clock};

use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

const TENTH: CalendarDay = CalendarDay {
    year: 2026,
    month: 11,
    day: 10,
};

#[derive(Clone, Copy, Debug)]
enum Action {
    Set(CalendarDay),
    Cancelled,
}

type CalendarApp = KitApp<String, Reactive<String>, Action>;

fn day_calendar(chosen: CalendarDay) -> View<Action> {
    calendar(
        derived("day calendar shown", move || CalendarShown {
            content: CalendarContent {
                id: ControlId::new("day calendar", 0),
                label: "Day".to_owned(),
                chosen,
                today: TENTH,
                words: CalendarWords {
                    months: [
                        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
                        "Nov", "Dec",
                    ],
                    weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
                    week_starts_on: Weekday::Sunday,
                },
            },
            from: Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0)),
            by_key: true,
        }),
        CalendarEvents {
            set: Action::Set,
            cancelled: || Action::Cancelled,
        },
    )
}

fn root(answer: &Reactive<String>) -> View<Action> {
    let answered = column(())
        .named("answer")
        .describe(Role::Text, "Answer")
        .describe_value(*answer);
    column((answered,))
        .named("root")
        .overlay(true, "day calendar", TENTH, day_calendar)
}

fn with_calendar_the_app_never_takes_away() -> CalendarApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: "none".to_owned(),
        make_values: |answer: &String| Reactive::new("answer", answer.clone()),
        stamp_values: |answer: &String, value: &Reactive<String>| value.set(answer.clone()),
        root,
        apply: |_, action| match action {
            Action::Set(day) => format!("set {}-{}-{}", day.year, day.month, day.day),
            Action::Cancelled => "cancelled".to_owned(),
        },
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 400.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn press(app: &mut CalendarApp, key: Key, modifiers: Modifiers) -> EventOutcome {
    let outcome = app.handle_event(at(
        10,
        HostEventKind::Key(KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers,
            text: None,
        }),
    ));
    app.draw_frame(frame_at(10));
    outcome
}

fn answer(app: &CalendarApp) -> Option<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|control| control.label == "Answer")
        .and_then(|control| control.value.clone())
}

fn focused(app: &CalendarApp) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|control| control.states.contains(ControlState::Focused))
        .map(|control| control.label.clone())
        .collect()
}

fn answered_with(key: &Key, held: ModifierKey) -> (EventOutcome, Option<String>) {
    let mut app = with_calendar_the_app_never_takes_away();
    let outcome = press(&mut app, key.clone(), Modifiers::NONE.with(held));
    (outcome, answer(&app))
}

const SHORTCUT_KEYS: [ModifierKey; 3] =
    [ModifierKey::Control, ModifierKey::Alt, ModifierKey::Command];

#[test]
fn an_open_calendar_takes_the_keys_that_type_before_the_text_under_it_until_its_panel_closes() {
    let mut app = with_calendar_the_app_never_takes_away();
    let open = app.takes_keys_before_text_input();

    press(&mut app, Key::Named(NamedKey::Escape), Modifiers::NONE);

    assert_eq!((open, app.takes_keys_before_text_input()), (true, false));
}

#[test]
fn return_sets_the_day_and_escape_cancels_whatever_is_held_with_them() {
    for held in SHORTCUT_KEYS {
        assert_eq!(
            answered_with(&Key::Named(NamedKey::Enter), held),
            (EventOutcome::Handled, Some("set 2026-11-10".to_owned()))
        );
        assert_eq!(
            answered_with(&Key::Named(NamedKey::Escape), held),
            (EventOutcome::Handled, Some("cancelled".to_owned()))
        );
    }
}

#[test]
fn tab_moves_the_focus_and_space_presses_the_button_it_is_on_whatever_is_held_with_them() {
    for held in SHORTCUT_KEYS {
        let mut app = with_calendar_the_app_never_takes_away();
        let modifiers = Modifiers::NONE.with(held);

        let tab = press(&mut app, Key::Named(NamedKey::Tab), modifiers);
        let after_tab = focused(&app);
        let space = press(&mut app, Key::Character(" ".to_owned()), modifiers);

        assert_eq!([tab, space], [EventOutcome::Handled; 2]);
        assert_eq!(after_tab, ["Cancel"]);
        assert_eq!(answer(&app), Some("cancelled".to_owned()));
    }
}

#[test]
fn a_calendar_passes_on_an_arrow_key_with_a_modifier_held() {
    for held in SHORTCUT_KEYS {
        assert_eq!(
            answered_with(&Key::Named(NamedKey::ArrowLeft), held),
            (EventOutcome::Ignored, Some("none".to_owned()))
        );
    }
}
