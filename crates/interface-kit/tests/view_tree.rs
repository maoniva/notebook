use std::cell::Cell;
use std::time::Duration;

use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Insets, Point, Rect, Scale, Size, Vector};
use host_contract::{
    App, AppArea, Appearance, EditMenu, EventOutcome, FrameRequest, Haptics, HitKind,
    HostAbilities, HostEvent, HostEventKind, HostRequest, HostState, HostTime, KeyConventions,
    PasteControl, PointerKind, PointerPhase, Preferences, Scrolling,
};
use interface_kit::{
    Alignment, DrawContext, KitApp, KitParts, Leaf, Length, PlacedView, Style, button, column,
    component, leaf, row, shown_when,
};
use reactive_values::{Reactive, Readable};

use crate::support::mouse;

fn state(size: Size, scale: f32) -> HostState {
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

const fn at(millis: u64, kind: HostEventKind) -> HostEvent {
    HostEvent {
        time: HostTime(Duration::from_millis(millis)),
        kind,
    }
}

const fn frame_at(millis: u64) -> FrameRequest {
    FrameRequest {
        time: HostTime(Duration::from_millis(millis)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    PressedOuter,
    PressedInner,
    HideInner,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Model {
    pressed: Vec<Action>,
    inner_shown: bool,
}

#[derive(Clone, Copy)]
struct Values {
    inner_shown: Reactive<bool>,
}

fn make_values(model: &Model) -> Values {
    Values {
        inner_shown: Reactive::new("inner shown", model.inner_shown),
    }
}

fn stamp_values(model: &Model, values: Values) {
    values.inner_shown.set(model.inner_shown);
}

fn apply(mut model: Model, action: Action) -> Model {
    if action == Action::HideInner {
        model.inner_shown = false;
    }
    model.pressed.push(action);
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

fn started_app(
    root: fn(Values) -> interface_kit::View<Action>,
    size: Size,
    scale: f32,
) -> KitApp<Model, Values, Action> {
    let mut app = KitApp::new(KitParts {
        model: Model {
            pressed: Vec::new(),
            inner_shown: true,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
    });
    app.handle_event(at(0, HostEventKind::Started(state(size, scale))));
    app
}

const fn sized(width: f32, height: f32) -> Style {
    Style {
        width: Length::Fixed(width),
        height: Length::Fixed(height),
        ..Style::COLUMN
    }
}

fn boxes(_: Values) -> interface_kit::View<Action> {
    column((
        column(()).named("top").style(sized(40.0, 20.0)),
        row((
            column(()).named("left").style(sized(30.0, 10.0)),
            column(()).named("right").style(Style {
                height: Length::Fixed(10.0),
                grow: 1.0,
                ..Style::COLUMN
            }),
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

const fn placed(name: &'static str, x: f32, y: f32, width: f32, height: f32) -> PlacedView {
    PlacedView {
        name,
        rect: Rect::new(Point::new(x, y), Size::new(width, height)),
    }
}

#[test]
fn views_are_laid_out_by_their_style_in_columns_and_rows() {
    let mut app = started_app(boxes, Size::new(200.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));

    assert_eq!(
        app.placed_views(),
        vec![
            placed("column", 0.0, 0.0, 200.0, 100.0),
            placed("top", 10.0, 10.0, 40.0, 20.0),
            placed("row", 10.0, 35.0, 180.0, 10.0),
            placed("left", 10.0, 35.0, 30.0, 10.0),
            placed("right", 50.0, 35.0, 140.0, 10.0),
        ]
    );
}

fn pressed_inside(_: Values) -> interface_kit::View<Action> {
    column((column(())
        .named("inner")
        .style(sized(50.0, 50.0))
        .on_press(Action::PressedInner)
        .hit_kind(HitKind::Text),))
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

    let on_inner = app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 30.0, 30.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 150.0, 150.0)),
    ));

    assert_eq!(on_inner, EventOutcome::Handled);
    assert_eq!(
        app.model().pressed,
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

fn centred(_: Values) -> interface_kit::View<Action> {
    row((column(()).named("centred").style(sized(50.0, 10.0)),)).style(Style {
        justify_children: Alignment::Centre,
        ..Style::ROW
    })
}

fn group_items(item: &DisplayItem) -> &Group {
    match item {
        DisplayItem::Group(group) => group,
        other => panic!("expected a group, but the item is {other:?}"),
    }
}

#[test]
fn an_offset_at_rest_is_rounded_to_whole_device_pixels() {
    let mut app = started_app(centred, Size::new(100.5, 20.0), 2.0);
    let frame = app.draw_frame(frame_at(0));

    let root = group_items(&frame.display_list.items()[0]);
    let centred_group = group_items(&root.items.items()[0]);

    assert_eq!(app.placed_views()[1].rect.origin, Point::new(25.25, 0.0));
    assert_eq!(centred_group.offset, Vector::new(25.5, 0.0));
}

fn two_buttons(_: Values) -> interface_kit::View<Action> {
    row((
        button("Outer")
            .named("outer button")
            .on_press(Action::PressedOuter),
        button("Inner")
            .named("inner button")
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
    let inner = app
        .placed_views()
        .into_iter()
        .find(|view| view.name == "inner button")
        .expect("the inner button is placed");
    let middle = Point::new(
        inner.rect.origin.x + inner.rect.size.width / 2.0,
        inner.rect.origin.y + inner.rect.size.height / 2.0,
    );

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Move, middle.x, middle.y)),
    ));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    app.draw_frame(frame_at(20));
    let after_hover = app.drawn_again().to_vec();
    app.draw_frame(frame_at(30));

    assert_eq!(requests, vec![HostRequest::Frame]);
    assert_eq!(after_hover, vec!["inner button"]);
    assert_eq!(app.drawn_again(), &[] as &[&str]);
}

struct Moving;

impl Leaf for Moving {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn is_still(&self) -> bool {
        false
    }
}

fn moving(_: Values) -> interface_kit::View<Action> {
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
    static PLANTED: Cell<Option<Reactive<u32>>> = const { Cell::new(None) };
}

fn outer(values: Values) -> interface_kit::View<Action> {
    let outer_count = Reactive::new("outer count", 7_u32);
    column((
        column(())
            .style(sized(20.0, 20.0))
            .on_press(Action::HideInner),
        shown_when(values.inner_shown, "inner", outer_count, inner),
    ))
}

fn inner(outer_count: Reactive<u32>) -> interface_kit::View<Action> {
    let inner_count = Reactive::new("inner count", outer_count.get() + 1);
    PLANTED.set(Some(inner_count));
    column(())
}

fn nested(values: Values) -> interface_kit::View<Action> {
    component("outer", values, outer)
}

#[test]
fn a_component_dropped_inside_one_that_stays_drops_its_scope_and_a_planted_handle_names_it() {
    let mut app = started_app(nested, Size::new(100.0, 100.0), 1.0);
    app.draw_frame(frame_at(0));
    let planted = PLANTED.get().expect("the inner component was set up");
    assert_eq!(planted.get(), 8);

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
    app.draw_frame(frame_at(20));

    let message = crate::panic_message(|| {
        let _ = planted.get();
    });
    assert_eq!(
        message,
        "the value `inner count`, made at crates/interface-kit/tests/view_tree.rs:346, was read at \
         crates/interface-kit/tests/view_tree.rs:369 after its scope `inner` was dropped"
    );
    assert_eq!(
        app.placed_views()
            .iter()
            .map(|view| view.name)
            .collect::<Vec<_>>(),
        vec!["outer", "column", "shown when"]
    );
}
