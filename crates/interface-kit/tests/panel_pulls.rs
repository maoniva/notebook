use geometry::Size;
use host_contract::{
    App, HostEvent, HostEventKind, HostState, PointerKind, PointerPhase, ScrollerMotion,
    ScrollerName, Scrolling,
};
use interface_kit::{
    DescribesControls, KitApp, KitParts, Length, OverlayOfViews, PanelContent, SliderAmounts,
    SliderChange, SliderEvents, Style, View, column, panel, slider,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::{finger_event_of, kit_app_offered_its_thread_s_working_time, mouse};
use crate::view_tree::{at, frame_at, never_kept, sized, state};

const AMOUNTS: SliderAmounts = SliderAmounts {
    least: 0,
    most: 100,
    step: 1,
    default: 50,
};

const PANEL_SCROLLER: ScrollerName = ScrollerName("panel");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Close,
    Slid(i64),
}

#[derive(Clone, Copy)]
struct Model {
    open: bool,
    amount: i64,
}

#[derive(Clone, Copy)]
struct Values {
    open: Reactive<bool>,
    amount: Reactive<i64>,
}

const fn apply(model: Model, action: Action) -> Model {
    match action {
        Action::Close => Model {
            open: false,
            ..model
        },
        Action::Slid(amount) => Model { amount, ..model },
    }
}

fn panel_with_a_slider(values: Values) -> View<Action> {
    let slider = slider(
        "amount",
        "Amount",
        values.amount,
        AMOUNTS,
        SliderEvents {
            words: |amount| format!("{amount}"),
            changed: |change: SliderChange| Action::Slid(change.value),
        },
    );
    panel(PanelContent {
        name: "panel",
        title: "Panel",
        scroller: PANEL_SCROLLER,
        line_length: 20.0,
        close: Action::Close,
        body: column((slider, column(()).style(sized(100.0, 900.0)))).style(Style {
            width: Length::Fill,
            ..Style::COLUMN
        }),
        foot: None,
    })
}

fn root(values: &Values) -> View<Action> {
    column(()).named("root").overlay_of_views(
        values.open,
        "panel overlay",
        *values,
        OverlayOfViews {
            set_up: panel_with_a_slider,
            close: Action::Close,
        },
    )
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

struct Run {
    app: KitApp<Model, Values, Action>,
}

impl Run {
    fn with_the_panel_open(host_state: HostState) -> Self {
        set_check_switch(CheckSwitch::On);
        let mut app = kit_app_offered_its_thread_s_working_time(KitParts {
            model: Model {
                open: true,
                amount: 50,
            },
            make_values: |model: &Model| Values {
                open: Reactive::new("panel open", model.open),
                amount: Reactive::new("amount", model.amount),
            },
            stamp_values: |model: &Model, values: &Values| {
                values.open.set(model.open);
                values.amount.set(model.amount);
            },
            root,
            apply,
            other_events: no_other_events,
            keeps_last_frame: never_kept,
        });
        app.keep_actions_applied();
        app.handle_event(at(0, HostEventKind::Started(host_state)));
        app.draw_frame(frame_at(0));
        app.draw_frame(frame_at(3_000));
        app.drain_requests(&mut Vec::new());
        Self { app }
    }

    fn finger(&mut self, millis: u64, phase: PointerPhase, x: f32, y: f32) {
        let finger = finger_event_of(1, phase, x, y);
        self.app
            .handle_event(at(millis, HostEventKind::Pointer(finger)));
    }

    fn scroller_moves(&mut self, millis: u64, scroller_offset: f64, motion: ScrollerMotion) {
        self.app.handle_event(at(
            millis,
            HostEventKind::ScrollerMoved {
                scroller: PANEL_SCROLLER,
                scroller_offset,
                motion,
            },
        ));
    }

    fn tops_after_a_frame(&mut self, millis: u64) -> (f32, f32) {
        self.app.draw_frame(frame_at(millis));
        let descriptions = self.app.control_descriptions();
        let top_of = |label: &str| {
            (descriptions.as_slice().iter())
                .find(|control| control.label == label)
                .map(|control| control.rect.origin.y)
                .expect("the panel and its slider are described")
        };
        (top_of("Panel"), top_of("Amount"))
    }
}

fn host_with(primary_pointer: PointerKind, scrolling: Scrolling) -> HostState {
    let mut host_state = state(Size::new(400.0, 600.0), 1.0);
    host_state.abilities.primary_pointer = primary_pointer;
    host_state.abilities.scrolling = scrolling;
    host_state
}

#[test]
fn a_slider_dragged_sideways_moves_neither_the_sheet_nor_its_body() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::AppMomentum));
    let before = run.tops_after_a_frame(3_010);
    let (_, slider_top) = before;
    run.finger(3_020, PointerPhase::Down, 100.0, slider_top + 10.0);
    run.finger(3_040, PointerPhase::Move, 140.0, slider_top + 12.0);
    run.finger(3_060, PointerPhase::Move, 140.0, slider_top + 300.0);

    assert_eq!(run.tops_after_a_frame(3_070), before);
    assert_eq!(run.app.actions_applied(), ["app: Slid(60)"]);
}

#[test]
fn a_finger_that_goes_down_from_a_slider_moves_the_sheet_and_not_the_slider() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::AppMomentum));
    let (panel_top, slider_top) = run.tops_after_a_frame(3_010);
    run.finger(3_020, PointerPhase::Down, 100.0, slider_top + 10.0);
    run.finger(3_040, PointerPhase::Move, 102.0, slider_top + 50.0);
    run.finger(3_060, PointerPhase::Move, 200.0, slider_top + 70.0);

    assert_eq!(
        run.tops_after_a_frame(3_070),
        (panel_top + 60.0, slider_top + 60.0)
    );
    assert_eq!(run.app.actions_applied(), Vec::<String>::new());
}

#[test]
fn a_floating_panel_follows_neither_a_finger_nor_a_pull_of_its_scroller() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Mouse, Scrolling::AppMomentum));
    let before = run.tops_after_a_frame(3_010);
    run.finger(3_020, PointerPhase::Down, 200.0, 300.0);
    run.finger(3_040, PointerPhase::Move, 200.0, 400.0);
    assert_eq!(run.tops_after_a_frame(3_050), before);

    let mut run = Run::with_the_panel_open(host_with(PointerKind::Mouse, Scrolling::HostScroller));
    let (panel_top, slider_top) = run.tops_after_a_frame(3_010);
    run.scroller_moves(3_020, -40.0, ScrollerMotion::Dragging);
    assert_eq!(
        run.tops_after_a_frame(3_030),
        (panel_top, slider_top + 40.0)
    );
}

#[test]
fn a_mouse_dragged_down_from_the_body_of_a_sheet_moves_nothing() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::AppMomentum));
    let before = run.tops_after_a_frame(3_010);
    for (millis, phase, y) in [
        (3_020, PointerPhase::Down, 300.0),
        (3_040, PointerPhase::Move, 400.0),
    ] {
        run.app
            .handle_event(at(millis, HostEventKind::Pointer(mouse(phase, 200.0, y))));
    }

    assert_eq!(run.tops_after_a_frame(3_050), before);
}

#[test]
fn a_sheet_that_turns_into_a_floating_panel_lets_go_of_a_finger_s_drag() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::AppMomentum));
    run.finger(3_020, PointerPhase::Down, 200.0, 300.0);
    run.finger(3_040, PointerPhase::Move, 200.0, 550.0);
    run.app.draw_frame(frame_at(3_050));
    let mouse_host = host_with(PointerKind::Mouse, Scrolling::AppMomentum);
    run.app
        .handle_event(at(3_060, HostEventKind::StateChanged(mouse_host)));
    run.app.draw_frame(frame_at(3_070));
    let (floating_top, _) = run.tops_after_a_frame(6_000);
    run.finger(6_010, PointerPhase::Move, 200.0, 580.0);
    run.finger(6_020, PointerPhase::Up, 200.0, 580.0);

    assert_eq!(run.tops_after_a_frame(6_030).0, floating_top);
    assert_eq!(run.app.actions_applied(), Vec::<String>::new());
}
