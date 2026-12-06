use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HitKind, HostEvent, HostEventKind, HostRequest, PointerPhase,
};
use interface_kit::{
    DrawContext, GroupNumbers, KitApp, KitParts, LayerKind, Leaf, Placing, Style, View, column,
    leaf, shown_when, wrapped,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::mouse;
use crate::view_tree::{at, frame_at, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Toggle,
    Move,
    Shade,
}

#[derive(Clone, Debug, PartialEq)]
struct Model {
    shown: bool,
    offset: f32,
    shade: u8,
}

#[derive(Clone, Copy)]
struct Values {
    shown: Reactive<bool>,
    offset: Reactive<f32>,
    shade: Reactive<u8>,
}

fn make_values(model: &Model) -> Values {
    Values {
        shown: Reactive::new("shown", model.shown),
        offset: Reactive::new("offset", model.offset),
        shade: Reactive::new("shade", model.shade),
    }
}

fn stamp_values(model: &Model, values: Values) {
    values.shown.set(model.shown);
    values.offset.set(model.offset);
    values.shade.set(model.shade);
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Toggle => model.shown = !model.shown,
        Action::Move => model.offset += 30.0,
        Action::Shade => model.shade = 200,
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

fn started_app(root: fn(Values) -> View<Action>, size: Size) -> KitApp<Model, Values, Action> {
    set_check_switch(CheckSwitch::On);
    let mut app = KitApp::new(KitParts {
        model: Model {
            shown: true,
            offset: 0.0,
            shade: 100,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: no_other_events,
    });
    app.handle_event(at(0, HostEventKind::Started(state(size, 1.0))));
    app
}

fn press_at(app: &mut KitApp<Model, Values, Action>, millis: u64, x: f32) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, 5.0)),
    ));
}

const TOGGLE_AT: f32 = 5.0;
const MOVE_AT: f32 = 15.0;
const SHADE_AT: f32 = 25.0;

const fn placed_at(x: f32, y: f32, style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..style
    }
}

fn presses() -> View<Action> {
    column((
        column(())
            .style(placed_at(0.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Toggle),
        column(())
            .style(placed_at(10.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Move),
        column(())
            .style(placed_at(20.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Shade),
    ))
    .style(placed_at(0.0, 0.0, sized(30.0, 10.0)))
}

fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: Colour::opaque(10, 20, 30),
    });
}

fn gather_layers(items: &DisplayList, layers: &mut Vec<(Vector, Layer)>) {
    for item in items.items() {
        if let DisplayItem::Group(Group {
            offset,
            layer,
            items,
            ..
        }) = item
        {
            if let Some(layer) = layer {
                layers.push((*offset, *layer));
            }
            gather_layers(items, layers);
        }
    }
}

fn drawn_layers(frame: &Frame) -> Vec<(Vector, Layer)> {
    let mut layers = Vec::new();
    gather_layers(&frame.display_list, &mut layers);
    layers
}

fn keys(frame: &Frame) -> Vec<u64> {
    drawn_layers(frame)
        .into_iter()
        .map(|(_, layer)| layer.key)
        .collect()
}

fn the_declared_layer(frame: &Frame) -> (Vector, Layer) {
    let layers = drawn_layers(frame);
    assert_eq!(layers.len(), 2, "the root's layer and the declared one");
    layers[1]
}

fn shown_layer(_: ()) -> View<Action> {
    column(())
        .style(sized(20.0, 20.0))
        .draw(fill_box)
        .layer(LayerKind::Pane)
}

fn layer_shown_when(values: Values) -> View<Action> {
    column((
        presses(),
        shown_when(values.shown, "shown layer", (), shown_layer),
    ))
}

#[test]
fn a_layer_s_key_is_the_same_across_frames_and_when_its_view_is_made_again_in_the_same_place() {
    let mut app = started_app(layer_shown_when, Size::new(100.0, 100.0));
    let first = keys(&app.draw_frame(frame_at(0)));
    let second = keys(&app.draw_frame(frame_at(10)));
    press_at(&mut app, 20, TOGGLE_AT);
    let hidden = keys(&app.draw_frame(frame_at(30)));
    press_at(&mut app, 40, TOGGLE_AT);
    let made_again = keys(&app.draw_frame(frame_at(50)));

    assert_eq!(first.len(), 2);
    assert_ne!(first[0], first[1]);
    assert_eq!(second, first);
    assert_eq!(hidden, vec![first[0]]);
    assert_eq!(made_again, first);
}

struct TwoGroupsOfOneKey;

impl interface_kit::WrappedControl for TwoGroupsOfOneKey {
    fn handle_event(&mut self, _: &HostEvent) -> EventOutcome {
        EventOutcome::Ignored
    }

    fn draw(&mut self, display_list: &mut DisplayList) {
        for _ in 0..2 {
            display_list.push(DisplayItem::Group(Group::new(DisplayList::new()).layered(
                Layer {
                    key: 7,
                    content_number: 1,
                    covered: rect(0.0, 0.0, 10.0, 10.0),
                },
            )));
        }
    }

    fn hit_kind(&self, _: Point) -> HitKind {
        HitKind::Background
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}
}

fn two_groups_of_one_key(_: Values) -> View<Action> {
    column((wrapped("two groups of one key", TwoGroupsOfOneKey),))
}

#[test]
fn a_frame_with_two_layer_groups_of_one_key_fails() {
    let mut app = started_app(two_groups_of_one_key, Size::new(100.0, 100.0));

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(0));
    });

    assert_eq!(message, "two layer groups of the frame have the key 7");
}

fn moved_layer(values: Values) -> View<Action> {
    column((
        presses(),
        column((column(()).style(sized(20.0, 20.0)).draw(fill_box),))
            .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
            .layer(LayerKind::Pane)
            .group_numbers_from(values.offset, |offset| GroupNumbers {
                offset: Vector::new(*offset, 0.0),
                ..GroupNumbers::NONE
            }),
    ))
}

#[test]
fn a_moved_layer_keeps_its_content_number_and_draws_nothing_again() {
    let mut app = started_app(moved_layer, Size::new(200.0, 100.0));
    let (before_offset, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, MOVE_AT);
    let (after_offset, after) = the_declared_layer(&app.draw_frame(frame_at(20)));

    assert_eq!(before_offset, Vector::new(20.0, 20.0));
    assert_eq!(after_offset, Vector::new(50.0, 20.0));
    assert_eq!(after.content_number, before.content_number);
    assert_eq!(app.drawn_again(), &[] as &[&str]);
}

fn shaded_layer(values: Values) -> View<Action> {
    column((
        presses(),
        column((column(())
            .style(sized(20.0, 20.0))
            .fill_from(values.shade, |shade, _| Some(Colour::opaque(*shade, 0, 0))),))
        .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
        .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_changed_value_read_inside_a_layer_raises_its_content_number() {
    let mut app = started_app(shaded_layer, Size::new(100.0, 100.0));
    let (_, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    let (_, unchanged) = the_declared_layer(&app.draw_frame(frame_at(10)));
    press_at(&mut app, 20, SHADE_AT);
    let (_, after) = the_declared_layer(&app.draw_frame(frame_at(30)));

    assert_eq!(unchanged.content_number, before.content_number);
    assert!(
        after.content_number > before.content_number,
        "{} after {}",
        after.content_number,
        before.content_number
    );
}

thread_local! {
    static PLANTED_SHADE: Cell<u8> = const { Cell::new(0) };
}

struct UntrackedShade;

impl Leaf for UntrackedShade {
    fn measure(&self) -> Size {
        Size::new(10.0, 10.0)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 10.0, 10.0),
            colour: Colour::opaque(PLANTED_SHADE.get(), 0, 0),
        });
    }
}

fn planted_fault(_: Values) -> View<Action> {
    column((
        presses(),
        column((leaf("untracked shade", UntrackedShade),))
            .named("planted layer")
            .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
            .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_view_that_changes_its_items_without_a_changed_read_fails_the_item_check_naming_it() {
    let mut app = started_app(planted_fault, Size::new(100.0, 100.0));
    app.draw_frame(frame_at(0));
    PLANTED_SHADE.set(90);

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(10));
    });

    assert_eq!(
        message,
        "the view `untracked shade` drew other items, or moved, in the layer `planted layer`, whose content number did \
         not change: a read went untracked"
    );
}

fn tall_layer(_: Values) -> View<Action> {
    column((
        presses(),
        column((
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
        ))
        .style(placed_at(0.0, 20.0, sized(100.0, 300.0)))
        .layer(LayerKind::ScrolledContent),
    ))
}

#[test]
fn a_layer_that_shows_more_of_the_same_content_keeps_its_content_number_while_its_covered_rectangle_grows()
 {
    let mut app = started_app(tall_layer, Size::new(100.0, 150.0));
    let (_, before) = the_declared_layer(&app.draw_frame(frame_at(0)));
    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(100.0, 400.0), 1.0)),
    ));
    let (_, after) = the_declared_layer(&app.draw_frame(frame_at(20)));

    assert_eq!(before.covered, rect(0.0, 0.0, 100.0, 200.0));
    assert_eq!(after.covered, rect(0.0, 0.0, 100.0, 300.0));
    assert_eq!(after.content_number, before.content_number);
}

fn one_box(_: Values) -> View<Action> {
    column((column(())
        .style(placed_at(5.0, 5.0, sized(10.0, 10.0)))
        .draw(fill_box),))
}

#[test]
fn the_kit_s_app_declares_the_root_as_a_layer_covering_what_its_views_draw() {
    let mut app = started_app(one_box, Size::new(100.0, 150.0));
    let frame = app.draw_frame(frame_at(0));

    let layers = drawn_layers(&frame);
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].0, Vector::new(0.0, 0.0));
    assert_eq!(layers[0].1.covered, rect(5.0, 5.0, 10.0, 10.0));
}
