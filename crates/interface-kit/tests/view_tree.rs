use std::cell::Cell;
use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Scale, Size};
use host_contract::{
    App, AppArea, Appearance, EditMenu, EventOutcome, Frame, FrameRequest, Haptics, HitKind,
    HostAbilities, HostEvent, HostEventKind, HostRequest, HostState, HostTime, KeyConventions,
    PasteControl, PointerEvent, PointerId, PointerKind, PointerPhase, Preferences, Scrolling,
};
use interface_kit::{
    Alignment, DrawContext, KitApp, KitParts, Leaf, Length, Placing, Style, View, button, column,
    component, leaf, row, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch, set_time_limit_clock};

use crate::support::mouse;

pub mod logged_app;

pub fn state(size: Size, scale: f32) -> HostState {
    HostState {
        area: AppArea {
            size,
            scale: Scale(scale),
            covered: Insets::default(),
            keyboard: None,
            window_buttons: None,
        },
        abilities: HostAbilities {
            primary_pointer: PointerKind::Mouse,
            draws_caret: false,
            draws_selection: false,
            handles_selection_gestures: false,
            scrolling: Scrolling::AppMomentum,
            key_conventions: KeyConventions::ControlKey,
            haptics: Haptics::NotPlayed,
            edit_menu: EditMenu::None,
            paste_control: PasteControl::Drawn,
            covered_top: host_contract::CoveredTop::Backed,
            secrets: host_contract::Secrets::Unavailable,
            window_growth: host_contract::WindowGrowth::EitherSide,
        },
        preferences: Preferences {
            appearance: Appearance::Light,
            double_click_interval: Duration::from_millis(500),
            caret_blink_interval: None,
            reduce_motion: false,
            body_text_size: 13,
        },
    }
}

pub const fn at(millis: u64, kind: HostEventKind) -> HostEvent {
    HostEvent {
        time: HostTime(Duration::from_millis(millis)),
        kind,
    }
}

pub const fn frame_at(millis: u64) -> FrameRequest {
    FrameRequest {
        time: HostTime(Duration::from_millis(millis)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PressedOuter,
    PressedInner,
    HideInner,
    Widen,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pressed: Vec<Action>,
    inner_shown: bool,
    leaf_width: f32,
}

#[derive(Clone, Copy)]
pub struct Values {
    pub inner_shown: Reactive<bool>,
    pressed: Reactive<Vec<Action>>,
    leaf_width: Reactive<f32>,
}

fn make_values(model: &Model) -> Values {
    Values {
        inner_shown: Reactive::new("inner shown", model.inner_shown),
        pressed: Reactive::new("pressed", model.pressed.clone()),
        leaf_width: Reactive::new("leaf width", model.leaf_width),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.inner_shown.set(model.inner_shown);
    values.pressed.set(model.pressed.clone());
    values.leaf_width.set(model.leaf_width);
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::HideInner => model.inner_shown = false,
        Action::Widen => model.leaf_width = 20.0,
        Action::PressedOuter | Action::PressedInner => {}
    }
    model.pressed.push(action);
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

pub const fn never_kept<M>(_: &M) -> bool {
    false
}

pub const fn stopped_clock() -> Duration {
    Duration::ZERO
}

pub fn started_app(
    root: fn(&Values) -> View<Action>,
    size: Size,
    scale: f32,
) -> KitApp<Model, Values, Action> {
    started_app_on(root, state(size, scale))
}

pub fn started_app_on(
    root: fn(&Values) -> View<Action>,
    host_state: HostState,
) -> KitApp<Model, Values, Action> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            pressed: Vec::new(),
            inner_shown: true,
            leaf_width: 10.0,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host_state)));
    app
}

pub fn pointer_at(
    app: &mut KitApp<Model, Values, Action>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> EventOutcome {
    app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, y))))
}

const BOX: Colour = Colour::opaque(10, 20, 30);
const PRESSED_OUTER: Colour = Colour::opaque(200, 0, 0);
const PRESSED_INNER: Colour = Colour::opaque(0, 0, 200);
const PRESSED_HIDE: Colour = Colour::opaque(0, 200, 0);
const PRESSED_WIDEN: Colour = Colour::opaque(200, 200, 0);

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: BOX,
    });
}

fn draw_presses(pressed: &Vec<Action>, _: &DrawContext, display_list: &mut DisplayList) {
    for action in pressed {
        let colour = match action {
            Action::PressedOuter => PRESSED_OUTER,
            Action::PressedInner => PRESSED_INNER,
            Action::HideInner => PRESSED_HIDE,
            Action::Widen => PRESSED_WIDEN,
        };
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
            colour,
        });
    }
}

pub fn presses(values: &Values) -> View<Action> {
    column(())
        .style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..Style::COLUMN
        })
        .draw_from(values.pressed, draw_presses)
}

fn gather_fills(items: &DisplayList, origin: Point, fills: &mut Vec<(Colour, Rect)>) {
    for item in items.items() {
        match item {
            DisplayItem::FillRect { rect, colour }
            | DisplayItem::FillRoundedRect { rect, colour, .. } => {
                fills.push((
                    *colour,
                    Rect::new(
                        Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                        rect.size,
                    ),
                ));
            }
            DisplayItem::Group(group) => gather_fills(
                &group.items,
                Point::new(origin.x + group.offset.x, origin.y + group.offset.y),
                fills,
            ),
            _ => {}
        }
    }
}

pub fn drawn_fills(frame: &Frame) -> Vec<(Colour, Rect)> {
    let mut fills = Vec::new();
    gather_fills(&frame.display_list, Point::new(0.0, 0.0), &mut fills);
    fills
}

fn drawn_boxes(frame: &Frame) -> Vec<Rect> {
    drawn_fills(frame)
        .into_iter()
        .filter(|(colour, _)| *colour == BOX)
        .map(|(_, rect)| rect)
        .collect()
}

pub fn drawn_presses(frame: &Frame) -> Vec<Action> {
    drawn_fills(frame)
        .into_iter()
        .filter_map(|(colour, _)| match colour {
            PRESSED_OUTER => Some(Action::PressedOuter),
            PRESSED_INNER => Some(Action::PressedInner),
            PRESSED_HIDE => Some(Action::HideInner),
            PRESSED_WIDEN => Some(Action::Widen),
            _ => None,
        })
        .collect()
}

pub const fn sized(width: f32, height: f32) -> Style {
    Style {
        width: Length::Fixed(width),
        height: Length::Fixed(height),
        ..Style::COLUMN
    }
}

pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn boxes(_: &Values) -> View<Action> {
    column((
        column(()).style(sized(40.0, 20.0)).draw(fill_box),
        row((
            column(()).style(sized(30.0, 10.0)).draw(fill_box),
            column(())
                .style(Style {
                    height: Length::Fixed(10.0),
                    grow: 1.0,
                    ..Style::COLUMN
                })
                .draw(fill_box),
        ))
        .style(Style {
            gap: 10.0,
            ..Style::ROW
        }),
    ))
    .style(Style {
        padding: Insets::new(10.0, 10.0, 10.0, 10.0),
        gap: 5.0,
        ..Style::COLUMN
    })
}

#[test]
fn views_are_laid_out_by_their_style_in_columns_and_rows() {
    let mut app = started_app(boxes, Size::new(200.0, 100.0), 1.0);
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        drawn_boxes(&frame),
        vec![
            rect(10.0, 10.0, 40.0, 20.0),
            rect(10.0, 35.0, 30.0, 10.0),
            rect(50.0, 35.0, 140.0, 10.0)
        ]
    );
}

fn pressed_inside(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(50.0, 50.0))
            .on_press(Action::PressedInner)
            .hit_kind(HitKind::Text),
        presses(values),
    ))
    .on_press(Action::PressedOuter)
    .hit_kind(HitKind::Control)
    .style(Style {
        padding: Insets::new(20.0, 20.0, 20.0, 20.0),
        ..Style::COLUMN
    })
}

#[test]
fn a_press_goes_to_the_topmost_view_under_the_pointer_that_takes_it_and_gives_its_action() {
    let mut app = started_app(pressed_inside, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    let on_inner = pointer_at(&mut app, 10, PointerPhase::Down, 30.0, 30.0);
    pointer_at(&mut app, 20, PointerPhase::Down, 150.0, 150.0);
    let frame = app.draw_frame(frame_at(30));

    assert_eq!(on_inner, EventOutcome::Handled);
    assert_eq!(
        drawn_presses(&frame),
        vec![Action::PressedInner, Action::PressedOuter]
    );
}

#[test]
fn the_hit_kind_is_the_topmost_view_s_under_the_point_and_the_background_outside_every_view() {
    let mut app = started_app(pressed_inside, Size::new(200.0, 200.0), 1.0);
    app.handle_event(at(
        0,
        HostEventKind::StateChanged(state(Size::new(100.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));

    assert_eq!(app.hit_kind(Point::new(30.0, 30.0)), HitKind::Text);
    assert_eq!(app.hit_kind(Point::new(90.0, 90.0)), HitKind::Control);
    assert_eq!(app.hit_kind(Point::new(150.0, 150.0)), HitKind::Background);
}

fn sidebar_with_a_button(_: &Values) -> View<Action> {
    column((column((button("Inner")
        .style(BUTTON_STYLE)
        .on_press(Action::PressedInner),))
    .hit_kind(HitKind::Control)
    .bare_paper()
    .style(sized(100.0, 200.0)),))
}

#[test]
fn a_view_s_own_surface_marked_bare_paper_is_bare_though_it_is_a_control_and_a_button_on_it_is_not()
{
    let mut app = started_app(sidebar_with_a_button, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    assert!(!app.is_bare_paper(Point::new(10.0, 10.0)));
    assert!(app.is_bare_paper(Point::new(50.0, 150.0)));
    assert_eq!(app.hit_kind(Point::new(50.0, 150.0)), HitKind::Control);
    assert!(app.is_bare_paper(Point::new(150.0, 150.0)));
}

#[test]
fn a_view_that_takes_presses_is_no_bare_paper() {
    let mut app = started_app(pressed_inside, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    assert!(!app.is_bare_paper(Point::new(30.0, 30.0)));
    assert!(!app.is_bare_paper(Point::new(150.0, 150.0)));
}

fn overlapped(values: &Values) -> View<Action> {
    column((
        column(())
            .style(sized(50.0, 50.0))
            .on_press(Action::PressedInner)
            .hit_kind(HitKind::Control),
        column(()).style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..sized(50.0, 50.0)
        }),
        presses(values),
    ))
}

fn button_under_overlay(_: &Values) -> View<Action> {
    column((
        button("Under")
            .style(BUTTON_STYLE)
            .on_press(Action::PressedInner),
        column(()).style(Style {
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..sized(50.0, 50.0)
        }),
    ))
}

#[test]
fn a_view_over_a_button_that_takes_nothing_leaves_the_hover_to_the_button() {
    let mut app = started_app(button_under_overlay, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Move, 10.0, 10.0);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(drawn_fills(&frame)[0].0, Colour::opaque(241, 240, 237));
}

#[test]
fn a_view_over_another_that_takes_nothing_leaves_the_press_and_the_hit_kind_to_the_one_under_it() {
    let mut app = started_app(overlapped, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(drawn_presses(&frame), vec![Action::PressedInner]);
    assert_eq!(app.hit_kind(Point::new(10.0, 10.0)), HitKind::Control);
}

fn centred(_: &Values) -> View<Action> {
    row((column(()).style(sized(50.0, 10.0)).draw(fill_box),)).style(Style {
        justify_children: Alignment::Centre,
        ..Style::ROW
    })
}

#[test]
fn an_offset_at_rest_is_rounded_to_whole_device_pixels() {
    let mut app = started_app(centred, Size::new(100.5, 20.0), 2.0);
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(drawn_boxes(&frame), vec![rect(25.5, 0.0, 50.0, 10.0)]);
}

fn nested_quarters(_: &Values) -> View<Action> {
    column((column((column(())
        .style(Style {
            placing: Placing::At(Point::new(0.25, 0.0)),
            ..sized(10.0, 10.0)
        })
        .draw(fill_box),))
    .style(Style {
        placing: Placing::At(Point::new(0.25, 0.0)),
        ..sized(20.0, 20.0)
    }),))
}

#[test]
fn a_view_is_drawn_at_its_place_in_the_app_area_rounded_once_not_at_each_of_its_parents() {
    let mut app = started_app(nested_quarters, Size::new(100.0, 100.0), 2.0);
    let frame = app.draw_frame(frame_at(0));

    assert_eq!(drawn_boxes(&frame), vec![rect(0.5, 0.0, 10.0, 10.0)]);
}

pub const BUTTON_STYLE: Style = Style {
    width: Length::Fixed(60.0),
    height: Length::Fixed(20.0),
    ..Style::ROW
};

fn two_buttons(_: &Values) -> View<Action> {
    row((
        button("Outer")
            .named("outer button")
            .style(BUTTON_STYLE)
            .on_press(Action::PressedOuter),
        button("Inner")
            .named("inner button")
            .style(BUTTON_STYLE)
            .on_press(Action::PressedInner),
    ))
    .style(Style {
        gap: 10.0,
        align_children: Alignment::Start,
        ..Style::ROW
    })
}

#[test]
fn hovering_a_button_draws_it_again_and_a_frame_with_nothing_changed_draws_nothing() {
    let mut app = started_app(two_buttons, Size::new(300.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Move, 100.0, 10.0);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    app.draw_frame(frame_at(20));
    let after_hover = app.drawn_again().to_vec();
    app.draw_frame(frame_at(30));

    assert_eq!(requests, vec![HostRequest::Frame]);
    assert_eq!(after_hover, vec!["inner button"]);
    assert_eq!(app.drawn_again(), &[] as &[String]);
}

#[test]
fn a_finger_that_presses_a_button_leaves_it_unhovered() {
    let mut app = started_app(two_buttons, Size::new(300.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));

    for (millis, phase) in [(10, PointerPhase::Down), (20, PointerPhase::Up)] {
        app.handle_event(at(
            millis,
            HostEventKind::Pointer(crate::support::pointer(
                PointerKind::Finger,
                phase,
                100.0,
                10.0,
            )),
        ));
    }
    app.draw_frame(frame_at(30));

    assert_eq!(app.drawn_again(), &[] as &[String]);
}

struct UntrackedWidth {
    width: Reactive<f32>,
}

impl Leaf<Action> for UntrackedWidth {
    fn measure(&self) -> Size {
        Size::new(self.width.get_untracked_for_kit(), 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}
}

fn untracked_leaf(values: &Values) -> View<Action> {
    column((
        column(()).style(sized(10.0, 10.0)).on_press(Action::Widen),
        leaf(
            "untracked width",
            UntrackedWidth {
                width: values.leaf_width,
            },
        ),
    ))
}

#[test]
fn the_check_for_missed_reads_measures_every_leaf_again_and_fails_the_frame_on_an_untracked_read() {
    set_check_switch(CheckSwitch::On);
    let mut app = started_app(untracked_leaf, Size::new(100.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    pointer_at(&mut app, 10, PointerPhase::Down, 5.0, 5.0);

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(20));
    });

    assert_eq!(
        message,
        "the derived value `untracked width` kept a result that differs from working it out again: a read went untracked"
    );
}

struct Moving;

impl Leaf<Action> for Moving {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn is_still(&self) -> bool {
        false
    }
}

fn moving(_: &Values) -> View<Action> {
    column((leaf("moving", Moving),))
}

#[test]
fn the_kit_asks_for_a_frame_after_each_frame_while_a_view_is_not_still() {
    let mut app = started_app(moving, Size::new(100.0, 100.0), 1.0);
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.clear();

    app.draw_frame(frame_at(0));
    app.drain_requests(&mut requests);

    assert_eq!(requests, vec![HostRequest::Frame]);
}

thread_local! {
    static PLANTED: Cell<Option<(Reactive<u32>, u32)>> = const { Cell::new(None) };
    static OUTER_PLANTED: Cell<Option<Reactive<u32>>> = const { Cell::new(None) };
}

fn outer(values: Values) -> View<Action> {
    let outer_count = Reactive::new("outer count", 7_u32);
    OUTER_PLANTED.set(Some(outer_count));
    column((
        column(())
            .style(sized(20.0, 20.0))
            .on_press(Action::HideInner),
        shown_when(values.inner_shown, "inner", outer_count, inner),
    ))
}

fn inner(outer_count: Reactive<u32>) -> View<Action> {
    let planted = (Reactive::new("inner count", outer_count.get() + 1), line!());
    PLANTED.set(Some(planted));
    column(())
}

fn nested(values: &Values) -> View<Action> {
    component("outer", *values, outer)
}

#[test]
fn a_component_dropped_inside_one_that_stays_drops_its_scope_and_a_planted_handle_names_it() {
    let mut app = started_app(nested, Size::new(100.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    let (planted, made_at) = PLANTED.get().expect("the inner component was set up");
    assert_eq!(planted.get(), 8);

    pointer_at(&mut app, 10, PointerPhase::Down, 5.0, 5.0);
    app.draw_frame(frame_at(20));

    let read_at = line!() + 2;
    let message = crate::panic_message(|| {
        let _ = planted.get();
    });
    assert_eq!(
        message,
        format!(
            "the value `inner count`, made at crates/interface-kit/tests/view_tree.rs:{made_at}, was read at \
             crates/interface-kit/tests/view_tree.rs:{read_at} after its scope `inner` was dropped"
        )
    );
    assert_eq!(
        OUTER_PLANTED
            .get()
            .expect("the outer component was set up")
            .get(),
        7
    );
}

fn inner_returned(_: Values) -> View<Action> {
    let planted = (Reactive::new("inner count", 3_u32), line!());
    PLANTED.set(Some(planted));
    column(()).style(sized(10.0, 10.0)).draw(fill_box)
}

fn outer_returning_inner(values: Values) -> View<Action> {
    component("inner", values, inner_returned)
}

fn component_returning_component(values: &Values) -> View<Action> {
    column((component("outer", *values, outer_returning_inner),))
}

#[test]
fn a_component_whose_set_up_returns_another_component_s_view_keeps_both_scopes() {
    let mut app = started_app(component_returning_component, Size::new(100.0, 100.0), 1.0);
    let frame = app.draw_frame(frame_at(0));

    let (planted, _) = PLANTED.get().expect("the inner component was set up");
    assert_eq!(planted.get(), 3);
    assert_eq!(drawn_boxes(&frame), vec![rect(0.0, 0.0, 10.0, 10.0)]);
}

const HELD_FILL: Colour = Colour::opaque(90, 0, 90);

fn fill_while_held(context: &DrawContext, display_list: &mut DisplayList) {
    if context.held() {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), context.size()),
            colour: HELD_FILL,
        });
    }
}

fn button_drawn_held(action: Action) -> View<Action> {
    column(())
        .style(BUTTON_STYLE)
        .on_press(action)
        .draw(fill_while_held)
}

fn held_button(_: &Values) -> View<Action> {
    column((button_drawn_held(Action::PressedInner),))
}

fn drawn_held(app: &mut KitApp<Model, Values, Action>, millis: u64) -> Vec<(Colour, Rect)> {
    drawn_fills(&app.draw_frame(frame_at(millis)))
        .into_iter()
        .filter(|(colour, _)| *colour == HELD_FILL)
        .collect()
}

#[test]
fn a_pressed_view_is_drawn_held_until_the_pointer_lets_go_of_it() {
    let mut app = started_app(held_button, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let held = drawn_held(&mut app, 20);
    pointer_at(&mut app, 30, PointerPhase::Up, 10.0, 10.0);
    let let_go = drawn_held(&mut app, 40);

    assert_eq!(held, vec![(HELD_FILL, rect(0.0, 0.0, 60.0, 20.0))]);
    assert_eq!(let_go, vec![]);
}

#[test]
fn a_cancelled_press_leaves_the_view_not_held() {
    let mut app = started_app(held_button, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    pointer_at(&mut app, 20, PointerPhase::Cancel, 10.0, 10.0);

    assert_eq!(drawn_held(&mut app, 30), vec![]);
}

fn held_button_that_hides_itself(values: &Values) -> View<Action> {
    column((shown_when(values.inner_shown, "self hiding", (), |()| {
        button_drawn_held(Action::HideInner)
    }),))
}

#[test]
fn a_release_after_the_pressed_view_went_lets_go_of_nothing() {
    let mut app = started_app(held_button_that_hides_itself, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    app.draw_frame(frame_at(20));
    pointer_at(&mut app, 30, PointerPhase::Up, 10.0, 10.0);

    assert_eq!(drawn_held(&mut app, 40), vec![]);
}

#[test]
fn a_release_away_from_the_pressed_view_lets_go_of_it() {
    let mut app = started_app(held_button, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    pointer_at(&mut app, 20, PointerPhase::Move, 150.0, 150.0);
    pointer_at(&mut app, 30, PointerPhase::Up, 150.0, 150.0);

    assert_eq!(drawn_held(&mut app, 40), vec![]);
}

fn two_held_buttons(_: &Values) -> View<Action> {
    row((
        button_drawn_held(Action::PressedOuter),
        button_drawn_held(Action::PressedInner),
    ))
    .style(Style {
        gap: 10.0,
        align_children: Alignment::Start,
        ..Style::ROW
    })
}

#[test]
fn a_press_by_another_pointer_lets_go_of_the_view_held_before() {
    let mut app = started_app(two_held_buttons, Size::new(200.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));

    pointer_at(&mut app, 10, PointerPhase::Down, 10.0, 10.0);
    let second_pointer = PointerEvent {
        pointer: PointerId(1),
        ..mouse(PointerPhase::Down, 80.0, 10.0)
    };
    app.handle_event(at(20, HostEventKind::Pointer(second_pointer)));

    assert_eq!(
        drawn_held(&mut app, 30),
        vec![(HELD_FILL, rect(70.0, 0.0, 60.0, 20.0))]
    );
}
