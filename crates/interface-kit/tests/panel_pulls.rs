use geometry::{Insets, Point, Rect, Size};
use host_contract::{
    App, HitKind, HostEvent, HostEventKind, HostState, NamedKey, PointerKind, PointerPhase,
    ScrollerMotion, ScrollerName, Scrolling,
};
use interface_kit::{
    ControlId, DescribesControls, DialogBody, DialogButton, DialogButtonKind, DialogContent,
    DialogEvents, KitApp, KitParts, Length, OverlayOfViews, PanelContent, PanelFoot, SliderAmounts,
    SliderChange, SliderEvents, Style, View, column, dialog, panel, slider,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::{
    NoProps, finger_event_of, key, kit_app_offered_its_thread_s_working_time, mouse,
};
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
    AskFirst,
    Answered,
    Slid(i64),
}

#[derive(Clone, Copy)]
struct Model {
    open: bool,
    asking: bool,
    amount: i64,
}

#[derive(Clone, Copy)]
struct Values {
    open: Reactive<bool>,
    asking: Reactive<bool>,
    amount: Reactive<i64>,
}

const fn apply(model: Model, action: Action) -> Model {
    match action {
        Action::Close => Model {
            open: false,
            ..model
        },
        Action::AskFirst => Model {
            asking: true,
            ..model
        },
        Action::Answered => Model {
            asking: false,
            ..model
        },
        Action::Slid(amount) => Model { amount, ..model },
    }
}

fn question(_: NoProps) -> View<Action> {
    dialog(
        Reactive::new(
            "question",
            DialogContent {
                id: ControlId::new("question", 0),
                title: "Sure?".to_owned(),
                message: None,
                body: DialogBody::Nothing,
                buttons: vec![DialogButton {
                    key: 0,
                    label: "Yes".to_owned(),
                    kind: DialogButtonKind::Default,
                }],
            },
        ),
        DialogEvents {
            answered: |_| Action::Answered,
        },
    )
}

fn amount_slider(name: &'static str, label: &'static str, values: Values) -> View<Action> {
    slider(
        name,
        label,
        values.amount,
        AMOUNTS,
        SliderEvents {
            words: |amount| format!("{amount}"),
            changed: |change: SliderChange| Action::Slid(change.value),
        },
    )
}

fn foot_with_a_slider(values: Values) -> View<Action> {
    column((amount_slider("foot amount", "Foot Amount", values),)).style(Style {
        padding: Insets::new(20.0, 0.0, 0.0, 0.0),
        ..Style::COLUMN
    })
}

fn panel_with_a_slider(values: Values) -> View<Action> {
    let slider = amount_slider("amount", "Amount", values);
    panel(PanelContent {
        name: "panel",
        title: "Panel",
        scroller: PANEL_SCROLLER,
        line_length: 20.0,
        close: Action::Close,
        body: column((slider, column(()).style(sized(100.0, 900.0))))
            .style(Style {
                width: Length::Fill,
                ..Style::COLUMN
            })
            .overlay(values.asking, "question", NoProps, question),
        foot: Some(PanelFoot::new("panel foot", values, foot_with_a_slider)),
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

fn asks_first_when_woken(_: &Model, event: &HostEvent) -> Option<Action> {
    (event.kind == HostEventKind::WokenByThread).then_some(Action::AskFirst)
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
                asking: false,
                amount: 50,
            },
            make_values: |model: &Model| Values {
                open: Reactive::new("panel open", model.open),
                asking: Reactive::new("asking", model.asking),
                amount: Reactive::new("amount", model.amount),
            },
            stamp_values: |model: &Model, values: &Values| {
                values.open.set(model.open);
                values.asking.set(model.asking);
                values.amount.set(model.amount);
            },
            root,
            apply,
            other_events: asks_first_when_woken,
            keeps_last_frame: never_kept,
        });
        app.keep_actions_applied();
        app.handle_event(at(0, HostEventKind::Started(host_state)));
        app.draw_frame(frame_at(0));
        app.draw_frame(frame_at(3_000));
        app.drain_requests(&mut Vec::new());
        Self { app }
    }

    fn ask_first(&mut self, millis: u64) {
        self.app
            .handle_event(at(millis, HostEventKind::WokenByThread));
        self.app.draw_frame(frame_at(millis));
    }

    fn answer_by_return(&mut self, millis: u64) {
        key(&mut self.app, millis, NamedKey::Enter);
        self.app.draw_frame(frame_at(millis));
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
        (
            self.shown_rect("Panel").origin.y,
            self.shown_rect("Amount").origin.y,
        )
    }

    fn slider_bottom_after_a_frame(&mut self, millis: u64) -> f32 {
        self.app.draw_frame(frame_at(millis));
        let rect = self.shown_rect("Amount");
        rect.origin.y + rect.size.height
    }

    fn shown_rect(&self, label: &str) -> Rect {
        (self.app.control_descriptions().as_slice().iter())
            .find(|control| control.label == label)
            .map(|control| control.rect)
            .expect("the panel and its slider are described")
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
    run.finger(3_020, PointerPhase::Down, 100.0, 62.0);
    run.finger(3_040, PointerPhase::Move, 140.0, 64.0);
    run.finger(3_060, PointerPhase::Move, 140.0, 352.0);

    assert_eq!(run.tops_after_a_frame(3_070), before);
    assert_eq!(run.app.actions_applied(), ["app: Slid(60)"]);
}

#[test]
fn a_finger_that_goes_down_from_a_slider_moves_the_sheet_and_not_the_slider() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::AppMomentum));
    run.finger(3_020, PointerPhase::Down, 100.0, 62.0);
    run.finger(3_040, PointerPhase::Move, 102.0, 102.0);
    run.finger(3_060, PointerPhase::Move, 200.0, 122.0);

    assert_eq!(run.tops_after_a_frame(3_070), (60.0, 112.0));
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
    run.scroller_moves(3_020, -40.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(3_030), (46.0, 86.0));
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

#[test]
fn a_pull_under_an_open_dialog_moves_no_sheet_and_closes_nothing() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.ask_first(3_010);
    run.scroller_moves(3_020, -20.0, ScrollerMotion::Dragging);
    run.scroller_moves(3_220, -250.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(3_230), (0.0, 302.0));
    run.scroller_moves(3_520, -250.0, ScrollerMotion::Decelerating);
    run.app.draw_frame(frame_at(3_530));

    assert_eq!(run.app.actions_applied(), Vec::<String>::new());
    assert_eq!(run.tops_after_a_frame(3_540).0, 0.0);
}

#[test]
fn a_sheet_pulled_down_as_a_dialog_opens_springs_back_and_closes_nothing() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.scroller_moves(3_020, -20.0, ScrollerMotion::Dragging);
    run.scroller_moves(3_220, -250.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(3_230), (250.0, 302.0));
    run.ask_first(3_240);
    run.scroller_moves(3_260, -300.0, ScrollerMotion::Dragging);
    run.app.draw_frame(frame_at(3_270));
    run.scroller_moves(3_520, -300.0, ScrollerMotion::Decelerating);
    run.app.draw_frame(frame_at(3_530));
    assert_eq!(run.app.actions_applied(), Vec::<String>::new());

    assert_eq!(run.tops_after_a_frame(6_000), (0.0, 52.0));
}

#[test]
fn the_rest_of_a_pull_moves_nothing_back_once_the_dialog_opened_during_it_has_closed() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.scroller_moves(3_020, -20.0, ScrollerMotion::Dragging);
    run.scroller_moves(3_220, -120.0, ScrollerMotion::Dragging);
    run.ask_first(3_240);
    run.scroller_moves(3_260, -130.0, ScrollerMotion::Dragging);
    run.app.draw_frame(frame_at(3_270));
    run.answer_by_return(5_000);
    assert_eq!(run.app.actions_applied(), ["app: Answered"]);
    assert_eq!(run.tops_after_a_frame(6_000), (0.0, 52.0));
    run.scroller_moves(6_010, -250.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(6_020), (0.0, 52.0));
    run.scroller_moves(6_030, -250.0, ScrollerMotion::Decelerating);

    assert_eq!(run.tops_after_a_frame(6_040), (0.0, 52.0));
    assert_eq!(run.app.actions_applied(), Vec::<String>::new());
}

#[test]
fn a_pull_that_finds_a_finger_dragging_the_sheet_by_its_header_scrolls_the_body() {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.finger(3_020, PointerPhase::Down, 100.0, 20.0);
    run.finger(3_040, PointerPhase::Move, 100.0, 50.0);
    run.scroller_moves(3_050, -40.0, ScrollerMotion::Dragging);

    assert_eq!(run.tops_after_a_frame(3_060), (30.0, 122.0));
}

#[test]
fn a_slider_dragged_sideways_on_a_host_that_owns_its_scrollers_moves_neither_the_sheet_nor_its_body()
 {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.finger(3_020, PointerPhase::Down, 100.0, 62.0);
    run.finger(3_040, PointerPhase::Move, 140.0, 64.0);
    run.finger(3_060, PointerPhase::Move, 140.0, 352.0);

    assert_eq!(run.tops_after_a_frame(3_070), (0.0, 52.0));
    assert_eq!(run.app.actions_applied(), ["app: Slid(60)"]);
}

fn pulled_and_on_its_way_back() -> Run {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    run.scroller_moves(3_020, -20.0, ScrollerMotion::Dragging);
    run.scroller_moves(3_220, -120.0, ScrollerMotion::Dragging);
    run.scroller_moves(3_520, -120.0, ScrollerMotion::Decelerating);
    run.app.draw_frame(frame_at(3_530));
    run
}

#[test]
fn a_scroller_caught_on_its_way_back_under_a_dialog_leaves_the_body_at_its_start() {
    let mut run = pulled_and_on_its_way_back();
    run.ask_first(3_540);
    run.scroller_moves(6_000, -100.0, ScrollerMotion::Decelerating);
    assert_eq!(run.tops_after_a_frame(6_010), (0.0, 52.0));
    run.scroller_moves(6_020, -100.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(6_030), (0.0, 52.0));
    run.scroller_moves(6_040, -130.0, ScrollerMotion::Dragging);
    assert_eq!(run.tops_after_a_frame(6_050), (0.0, 52.0));
    run.scroller_moves(6_060, -130.0, ScrollerMotion::Decelerating);

    assert_eq!(run.tops_after_a_frame(6_070), (0.0, 52.0));
    assert_eq!(run.app.actions_applied(), Vec::<String>::new());
}

#[test]
fn a_caught_scroller_that_no_drag_follows_scrolls_the_body_on_from_its_start_once_past_it() {
    let mut run = pulled_and_on_its_way_back();
    run.ask_first(3_540);
    run.scroller_moves(6_000, -100.0, ScrollerMotion::Decelerating);
    run.scroller_moves(6_020, -100.0, ScrollerMotion::Dragging);
    run.scroller_moves(6_040, -10.0, ScrollerMotion::Dragging);
    let at_start = run.slider_bottom_after_a_frame(6_050);
    run.scroller_moves(6_060, 4.0, ScrollerMotion::Dragging);
    let just_past_the_start = run.slider_bottom_after_a_frame(6_070);
    run.scroller_moves(6_080, 15.0, ScrollerMotion::Dragging);
    let further_on = run.slider_bottom_after_a_frame(6_090);

    assert_eq!(
        (at_start, just_past_the_start, further_on),
        (88.0, 84.0, 73.0)
    );
}

#[test]
fn a_scroller_caught_on_its_way_back_while_a_finger_holds_the_header_leaves_the_body_at_its_start()
{
    let mut run = pulled_and_on_its_way_back();
    run.scroller_moves(6_000, -100.0, ScrollerMotion::Decelerating);
    run.app.draw_frame(frame_at(6_010));
    run.finger(6_020, PointerPhase::Down, 100.0, 20.0);
    run.finger(6_030, PointerPhase::Move, 100.0, 50.0);
    run.scroller_moves(6_040, -110.0, ScrollerMotion::Dragging);

    assert_eq!(run.tops_after_a_frame(6_050), (30.0, 82.0));
}

#[test]
fn a_scroller_caught_on_its_way_back_once_the_panel_floats_leaves_the_body_at_its_start() {
    let mut run = pulled_and_on_its_way_back();
    let mouse_host = host_with(PointerKind::Mouse, Scrolling::HostScroller);
    run.app
        .handle_event(at(3_540, HostEventKind::StateChanged(mouse_host)));
    run.app.draw_frame(frame_at(3_550));
    assert_eq!(run.tops_after_a_frame(6_000), (46.0, 46.0));
    run.scroller_moves(6_010, -110.0, ScrollerMotion::Dragging);

    assert_eq!(run.tops_after_a_frame(6_020), (46.0, 46.0));
}

#[test]
fn a_sheet_s_header_and_foot_their_controls_and_what_shows_above_it_keep_pans_and_its_body_is_a_control()
 {
    let mut run = Run::with_the_panel_open(host_with(PointerKind::Finger, Scrolling::HostScroller));
    let foot_slider = run.shown_rect("Foot Amount").origin;
    let done = run.shown_rect("Done").origin;
    let bare_header = Point::new(100.0, 20.0);
    let done_button = Point::new(done.x + 10.0, done.y + 10.0);
    let bare_foot = Point::new(foot_slider.x + 10.0, foot_slider.y - 10.0);
    let slider_in_foot = Point::new(foot_slider.x + 10.0, foot_slider.y + 10.0);
    let bare_body = Point::new(200.0, 300.0);
    assert_eq!(
        [bare_header, done_button, bare_foot, slider_in_foot].map(|point| run.app.hit_kind(point)),
        [HitKind::KeepsPans; 4]
    );
    assert_eq!(run.app.hit_kind(bare_body), HitKind::Control);

    run.finger(3_020, PointerPhase::Down, bare_header.x, bare_header.y);
    run.finger(3_040, PointerPhase::Move, bare_header.x, 140.0);
    assert_eq!(run.tops_after_a_frame(3_050).0, 120.0);
    let above_the_moved_sheet = Point::new(200.0, 60.0);
    assert_eq!(run.app.hit_kind(above_the_moved_sheet), HitKind::KeepsPans);
}
