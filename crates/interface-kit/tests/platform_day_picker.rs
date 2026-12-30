use geometry::{Point, Rect, Size};
use host_contract::{
    App, DayPickers, DaysSinceEpoch, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, Key, KeyEvent, KeyState, Modifiers, NamedKey, PlatformDayPicker, PointerPhase,
    RequestId, ServiceFailure, ServiceRequest, ServiceResult,
};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarWords, ControlId, DAY_PICKER_VERSIONS, DayPickerEvents,
    DayPickerShown, DescribesControls, KitApp, KitParts, Role, VersionOnEachPlatform, View,
    Weekday, column, day_picker_wanting,
};
use reactive_values::{Reactive, Readable, derived, set_time_limit_clock};

use crate::support::{able_ios_host, able_linux_host, able_macos_host, draws_nothing, mouse_at};
use crate::view_tree::{at, frame_at, never_kept, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Set(CalendarDay),
    GivenUp,
    ClosedFromOutside,
}

#[derive(Debug)]
struct Model {
    open: bool,
    actions: Vec<Action>,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    open: Reactive<bool>,
    actions: Reactive<Vec<Action>>,
}

type FruitApp = KitApp<Model, Values, Action>;

fn apply(mut model: Model, action: Action) -> Model {
    model.open = false;
    model.actions.push(action);
    model
}

const OPENED_ON: CalendarDay = CalendarDay {
    year: 2026,
    month: 12,
    day: 29,
};

fn picked_on(wanted: VersionOnEachPlatform) -> View<Action> {
    let shown = derived("fruit day picker shown", || DayPickerShown {
        content: CalendarContent {
            id: ControlId::new("fruit day picker", 0),
            label: "Picked On".to_owned(),
            chosen: OPENED_ON,
            today: OPENED_ON,
            words: CalendarWords {
                months: ["Month"; 12],
                weekdays: ["Day"; 7],
                week_starts_on: Weekday::Sunday,
            },
        },
        from: Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 20.0)),
        by_key: false,
    });
    day_picker_wanting(
        wanted,
        shown,
        DayPickerEvents {
            set: Action::Set,
            cancelled: || Action::GivenUp,
        },
    )
}

fn root(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.open,
        "fruit day picker",
        DAY_PICKER_VERSIONS,
        picked_on,
    )
}

fn root_with_ours_on_ios(values: &Values) -> View<Action> {
    column(()).named("root").overlay(
        values.open,
        "fruit day picker",
        DAY_PICKER_VERSIONS.with_ours_on_ios(),
        picked_on,
    )
}

fn closed_from_outside(_: &Model, event: &HostEvent) -> Option<Action> {
    matches!(event.kind, HostEventKind::WindowFocus(false)).then_some(Action::ClosedFromOutside)
}

const fn showing_day_pickers(mut state: HostState) -> HostState {
    state.area.size = Size::new(500.0, 400.0);
    state.abilities.day_pickers = DayPickers::Platform;
    state
}

fn picking() -> FruitApp {
    picking_on(able_ios_host(), root)
}

fn picking_on(host: HostState, root: fn(&Values) -> View<Action>) -> FruitApp {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            open: true,
            actions: Vec::new(),
        },
        make_values: |model: &Model| Values {
            open: Reactive::new("fruit day picker open", model.open),
            actions: Reactive::new("fruit day picker actions", Vec::new()),
        },
        stamp_values: |model: &Model, values: &Values| {
            values.open.set(model.open);
            values.actions.set(model.actions.clone());
        },
        root,
        apply,
        other_events: closed_from_outside,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(showing_day_pickers(host))));
    app.draw_frame(frame_at(0));
    app
}

fn shows_our_calendar(app: &FruitApp) -> bool {
    (app.control_descriptions().as_slice().iter())
        .any(|control| control.role == Role::Calendar && control.label == "Picked On")
}

fn picker_requests(app: &mut FruitApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.retain(|request| {
        matches!(
            request,
            HostRequest::Service { .. } | HostRequest::CloseDayPicker(_)
        )
    });
    requests
}

fn picker_asked_for(app: &mut FruitApp) -> (RequestId, PlatformDayPicker) {
    match picker_requests(app).as_slice() {
        [
            HostRequest::Service {
                id,
                service: ServiceRequest::ShowDayPicker(picker),
            },
        ] => (*id, picker.clone()),
        other => panic!("one day picker is asked for, not {other:?}"),
    }
}

fn reply(app: &mut FruitApp, id: RequestId, result: ServiceResult) {
    app.handle_event(at(100, HostEventKind::ServiceReply { id, result }));
}

fn actions(app: &FruitApp) -> Vec<Action> {
    app.values().actions.get()
}

const fn key_down(key: NamedKey) -> KeyEvent {
    KeyEvent {
        key: Key::Named(key),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
        text: None,
    }
}

fn press_escape(app: &mut FruitApp, millis: u64) -> EventOutcome {
    app.handle_event(at(millis, HostEventKind::Key(key_down(NamedKey::Escape))))
}

#[test]
fn a_day_picker_is_handed_to_the_host_once_with_what_the_day_is_for_and_the_day_it_opens_on() {
    let mut app = picking();

    assert_eq!(
        picker_asked_for(&mut app).1,
        PlatformDayPicker {
            label: "Picked On".to_owned(),
            day: DaysSinceEpoch(20_816),
        }
    );
    app.handle_event(at(50, HostEventKind::Wake));
    app.draw_frame(frame_at(50));
    assert_eq!(picker_requests(&mut app), []);
}

#[test]
fn a_day_picker_draws_nothing_and_lets_nothing_past_until_it_closed() {
    let mut app = picking();
    let (id, _) = picker_asked_for(&mut app);

    assert!(draws_nothing(&app.draw_frame(frame_at(50)).display_list));
    assert_eq!(app.hit_kind(Point::new(250.0, 150.0)), HitKind::Control);
    assert_eq!(
        mouse_at(&mut app, 60, PointerPhase::Down, 250.0, 150.0),
        EventOutcome::Handled
    );
    assert_eq!(press_escape(&mut app, 70), EventOutcome::Handled);
    assert_eq!(actions(&app), []);

    reply(&mut app, id, ServiceResult::DayPicked(None));
    assert_eq!(press_escape(&mut app, 110), EventOutcome::Ignored);
}

#[test]
fn the_day_picked_is_sent_once_and_the_picker_goes_without_being_closed_again() {
    let mut app = picking();
    let (id, _) = picker_asked_for(&mut app);

    let new_year = ServiceResult::DayPicked(Some(DaysSinceEpoch(20_819)));
    reply(&mut app, id, new_year);

    assert_eq!(
        actions(&app),
        [Action::Set(CalendarDay {
            year: 2027,
            month: 1,
            day: 1,
        })]
    );
    app.draw_frame(frame_at(100));
    assert_eq!(picker_requests(&mut app), []);
}

#[test]
fn a_picker_given_up_or_never_shown_sends_that_it_was_cancelled() {
    for result in [
        ServiceResult::DayPicked(None),
        ServiceResult::Failed(ServiceFailure::Unavailable),
    ] {
        let mut app = picking();
        let (id, _) = picker_asked_for(&mut app);

        reply(&mut app, id, result);

        assert_eq!(actions(&app), [Action::GivenUp]);
    }
}

#[test]
fn a_picker_whose_opener_closes_it_is_closed_and_the_day_that_crosses_it_is_dropped() {
    let mut app = picking();
    let (id, _) = picker_asked_for(&mut app);

    app.handle_event(at(50, HostEventKind::WindowFocus(false)));
    app.draw_frame(frame_at(50));
    assert_eq!(picker_requests(&mut app), [HostRequest::CloseDayPicker(id)]);
    let crossing = ServiceResult::DayPicked(Some(DaysSinceEpoch(20_819)));
    reply(&mut app, id, crossing);

    assert_eq!(actions(&app), [Action::ClosedFromOutside]);
}

#[test]
fn a_day_picker_wanted_as_ours_on_ios_is_our_calendar_there_and_sends_the_same() {
    let mut app = picking_on(able_ios_host(), root_with_ours_on_ios);

    assert_eq!(picker_requests(&mut app), []);
    assert!(shows_our_calendar(&app));

    app.handle_event(at(50, HostEventKind::Key(key_down(NamedKey::ArrowRight))));
    app.handle_event(at(60, HostEventKind::Key(key_down(NamedKey::Enter))));

    assert_eq!(
        actions(&app),
        [Action::Set(CalendarDay {
            year: 2026,
            month: 12,
            day: 30,
        })]
    );
}

#[test]
fn a_day_picker_is_our_calendar_off_the_iphone_though_the_host_shows_day_pickers() {
    for host in [able_macos_host(), able_linux_host()] {
        let mut app = picking_on(host, root);

        assert_eq!(picker_requests(&mut app), []);
        assert!(shows_our_calendar(&app));
    }
}
