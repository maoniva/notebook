use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, Frame, Haptics, HostEvent, HostEventKind, PointerPhase, ScrollAxis, ScrollBar,
    ScrollerName,
};
use interface_kit::{
    CoastTimes, ControlId, DrawContext, Goal, GroupNumbers, KitApp, KitParts, LayerKind, Leaf,
    Motion, Placing, ScrollViewOptions, Style, View, animated, animation, column, leaf,
    scroll_view, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch};

use crate::support::{drawn_layers, fill_box, mouse};
use crate::view_tree::logged_app::{self, Logged, described_button, place_of, press_key, tab};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Toggle,
    Move,
    Shade,
    Nudge,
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

fn stamp_values(model: &Model, values: &Values) {
    values.shown.set(model.shown);
    values.offset.set(model.offset);
    values.shade.set(model.shade);
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Toggle => model.shown = !model.shown,
        Action::Move => model.offset += 30.0,
        Action::Shade => model.shade = 200,
        Action::Nudge => model.offset += 0.3,
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

fn started_app(root: fn(&Values) -> View<Action>, size: Size) -> KitApp<Model, Values, Action> {
    started_app_at_scale(root, size, 1.0)
}

fn started_app_at_scale(
    root: fn(&Values) -> View<Action>,
    size: Size,
    scale: f32,
) -> KitApp<Model, Values, Action> {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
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
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(state(size, scale))));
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
const NUDGE_AT: f32 = 35.0;

const ROOT_KEY: u64 = 14_695_981_039_346_656_037;
const PANE_KEY: u64 = 4_116_863_941_369_023_524;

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
        column(())
            .style(placed_at(30.0, 0.0, sized(10.0, 10.0)))
            .on_press(Action::Nudge),
    ))
    .style(placed_at(0.0, 0.0, sized(40.0, 10.0)))
}

fn content_numbers(frame: &Frame) -> Vec<u64> {
    drawn_layers(frame)
        .into_iter()
        .map(|(_, layer)| layer.content_number)
        .collect()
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

fn layer_shown_when(values: &Values) -> View<Action> {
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

    assert_eq!(first, vec![ROOT_KEY, PANE_KEY]);
    assert_eq!(second, vec![ROOT_KEY, PANE_KEY]);
    assert_eq!(hidden, vec![ROOT_KEY]);
    assert_eq!(made_again, vec![ROOT_KEY, PANE_KEY]);
}

fn draw_two_groups_of_one_key(_: &DrawContext, display_list: &mut DisplayList) {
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

fn two_groups_of_one_key(_: &Values) -> View<Action> {
    column((column(())
        .style(sized(10.0, 10.0))
        .draw(draw_two_groups_of_one_key),))
}

#[test]
fn a_frame_with_two_layer_groups_of_one_key_fails() {
    let mut app = started_app(two_groups_of_one_key, Size::new(100.0, 100.0));

    let message = crate::panic_message(|| {
        app.draw_frame(frame_at(0));
    });

    assert_eq!(message, "two layer groups of the frame have the key 7");
}

fn moved_layer(values: &Values) -> View<Action> {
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
    assert_eq!((before.content_number, after.content_number), (9, 9));
    assert_eq!(app.drawn_again(), &[] as &[String]);
}

#[test]
fn a_layer_that_only_moves_leaves_the_content_number_of_the_layer_around_it_as_it_was() {
    let mut app = started_app(moved_layer, Size::new(200.0, 100.0));
    let before = drawn_layers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, MOVE_AT);
    let after = drawn_layers(&app.draw_frame(frame_at(20)));

    assert_eq!(after[1].0, Vector::new(50.0, 20.0));
    assert_eq!(after[0], before[0]);
}

fn views_placed_by_a_value(values: &Values, draws: bool) -> View<Action> {
    let placed = column(())
        .named("placed")
        .style_from(values.offset, |offset| {
            placed_at(20.0 + *offset, 20.0, sized(20.0, 20.0))
        });
    let box_that_stays = column(())
        .style(placed_at(0.0, 50.0, sized(100.0, 20.0)))
        .draw(fill_box);
    let placed = if draws { placed.draw(fill_box) } else { placed };
    column((presses(), placed, box_that_stays))
}

fn root_s_content_numbers_as_a_view_is_placed_elsewhere(
    root: fn(&Values) -> View<Action>,
) -> (u64, u64) {
    let mut app = started_app(root, Size::new(200.0, 100.0));
    let before = content_numbers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, MOVE_AT);
    let after = content_numbers(&app.draw_frame(frame_at(20)));
    (before[0], after[0])
}

#[test]
fn a_view_placed_elsewhere_raises_its_layer_s_content_number_only_if_it_draws() {
    let (before, after) = root_s_content_numbers_as_a_view_is_placed_elsewhere(|values| {
        views_placed_by_a_value(values, false)
    });
    assert_eq!(after, before);

    let (before, after) = root_s_content_numbers_as_a_view_is_placed_elsewhere(|values| {
        views_placed_by_a_value(values, true)
    });
    assert!(after > before, "{after} after {before}");
}

fn clip_placed_by_a_value(values: &Values) -> View<Action> {
    column((
        presses(),
        scroll_view(
            ScrollViewOptions {
                scroller: ScrollerName("clip"),
                axis: ScrollAxis::Vertical,
                scroll_bar: ScrollBar::Hidden,
                line_length: 10.0,
            },
            column(()).style(sized(20.0, 20.0)).draw(fill_box),
        )
        .style_from(values.offset, |offset| {
            placed_at(20.0 + *offset, 20.0, sized(20.0, 20.0))
        }),
    ))
}

#[test]
fn a_view_that_draws_nothing_but_clips_raises_its_layer_s_content_number_as_it_is_placed_elsewhere()
{
    let (before, after) =
        root_s_content_numbers_as_a_view_is_placed_elsewhere(clip_placed_by_a_value);
    assert!(after > before, "{after} after {before}");
}

fn shaded_layer(values: &Values) -> View<Action> {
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

    assert_eq!(
        (
            before.content_number,
            unchanged.content_number,
            after.content_number
        ),
        (9, 9, 12)
    );
}

thread_local! {
    static PLANTED_SHADE: Cell<u8> = const { Cell::new(0) };
}

struct UntrackedShade;

impl Leaf<Action> for UntrackedShade {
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

fn planted_fault(_: &Values) -> View<Action> {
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

fn tall_layer(_: &Values) -> View<Action> {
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
    assert_eq!((before.content_number, after.content_number), (11, 11));
}

fn boxes_on_a_tall_card(_: &Values) -> View<Action> {
    column((column((
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
    ))
    .style(placed_at(0.0, 0.0, sized(100.0, 300.0)))
    .draw(fill_box)
    .layer(LayerKind::ScrolledContent),))
}

#[test]
fn a_view_that_comes_into_sight_or_goes_out_of_it_inside_what_its_layer_covers_raises_the_content_number()
 {
    let mut app = started_app(boxes_on_a_tall_card, Size::new(100.0, 150.0));
    let mut drawn = vec![the_declared_layer(&app.draw_frame(frame_at(0))).1];
    for (millis, height) in [(10, 160.0), (20, 400.0), (30, 410.0), (40, 150.0)] {
        app.handle_event(at(
            millis,
            HostEventKind::StateChanged(state(Size::new(100.0, height), 1.0)),
        ));
        drawn.push(the_declared_layer(&app.draw_frame(frame_at(millis + 5))).1);
    }

    assert!(
        (drawn.iter()).all(|layer| layer.covered == rect(0.0, 0.0, 100.0, 300.0)),
        "{drawn:?}"
    );
    let raised: Vec<bool> = drawn
        .windows(2)
        .map(|pair| pair[1].content_number > pair[0].content_number)
        .collect();
    assert_eq!(raised, [false, true, false, true]);
}

fn one_box(_: &Values) -> View<Action> {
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

fn layer_with_a_view_shown_when(values: &Values) -> View<Action> {
    column((
        presses(),
        column(())
            .style(placed_at(50.0, 0.0, sized(10.0, 10.0)))
            .fill_from(values.shade, |shade, _| Some(Colour::opaque(*shade, 0, 0))),
        column((shown_when(values.shown, "shown box", (), shown_box),)).style(placed_at(
            0.0,
            20.0,
            sized(40.0, 40.0),
        )),
    ))
}

fn shown_box(_: ()) -> View<Action> {
    column(())
        .style(placed_at(0.0, 0.0, sized(20.0, 20.0)))
        .draw(fill_box)
}

#[test]
fn a_view_that_goes_when_its_value_turns_false_raises_its_layer_s_content_number() {
    let mut app = started_app(layer_with_a_view_shown_when, Size::new(100.0, 100.0));
    let mounted = content_numbers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, SHADE_AT);
    let shaded = content_numbers(&app.draw_frame(frame_at(20)));
    press_at(&mut app, 30, TOGGLE_AT);
    let gone = content_numbers(&app.draw_frame(frame_at(40)));
    press_at(&mut app, 50, TOGGLE_AT);
    let back = content_numbers(&app.draw_frame(frame_at(60)));

    assert_eq!(
        (mounted, shaded, gone, back),
        (vec![11], vec![13], vec![17], vec![23])
    );
}

fn nudged_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((column(())
            .style(placed_at(12.5, 0.0, sized(10.0, 10.0)))
            .draw(fill_box),))
        .style(placed_at(20.0, 20.0, sized(40.0, 40.0)))
        .layer(LayerKind::Pane)
        .group_numbers_from(values.offset, |offset| GroupNumbers {
            offset: Vector::new(*offset, 0.0),
            ..GroupNumbers::NONE
        }),
    ))
}

fn drawn_boxes(frame: &Frame) -> Vec<Rect> {
    crate::view_tree::drawn_fills(frame)
        .into_iter()
        .map(|(_, rect)| rect)
        .collect()
}

#[test]
fn a_layer_moved_by_parts_of_a_pixel_keeps_each_view_s_place_in_it_and_its_content_number() {
    let mut app = started_app(nudged_layer, Size::new(100.0, 100.0));
    let at_rest = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, NUDGE_AT);
    let nudged_once = app.draw_frame(frame_at(20));
    press_at(&mut app, 30, NUDGE_AT);
    let nudged_twice = app.draw_frame(frame_at(40));

    assert_eq!(
        [&at_rest, &nudged_once, &nudged_twice].map(drawn_boxes),
        [
            vec![rect(33.0, 20.0, 10.0, 10.0)],
            vec![rect(33.0, 20.0, 10.0, 10.0)],
            vec![rect(34.0, 20.0, 10.0, 10.0)],
        ]
    );
    assert_eq!(
        [&at_rest, &nudged_once, &nudged_twice]
            .map(|frame| the_declared_layer(frame).1.content_number),
        [9, 9, 9]
    );
}

#[test]
fn a_layer_moved_at_a_scale_of_one_and_a_half_keeps_its_content_number() {
    let mut app = started_app_at_scale(nudged_layer, Size::new(100.0, 100.0), 1.5);
    let before = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, MOVE_AT);
    let after = app.draw_frame(frame_at(20));

    assert_eq!(
        [&before, &after].map(|frame| the_declared_layer(frame).1.content_number),
        [10, 10]
    );
}

#[test]
fn a_layer_moved_by_part_of_a_pixel_at_a_scale_of_three_keeps_its_content_number() {
    let mut app = started_app_at_scale(nudged_layer, Size::new(100.0, 100.0), 3.0);
    let before = app.draw_frame(frame_at(0));
    press_at(&mut app, 10, NUDGE_AT);
    let after = app.draw_frame(frame_at(20));

    assert_eq!(
        [&before, &after].map(|frame| the_declared_layer(frame).1.content_number),
        [10, 10]
    );
}

#[test]
fn a_change_of_scale_raises_every_layer_s_content_number() {
    let mut app = started_app(nudged_layer, Size::new(100.0, 100.0));
    let before = content_numbers(&app.draw_frame(frame_at(0)));
    app.handle_event(at(
        10,
        HostEventKind::StateChanged(state(Size::new(100.0, 100.0), 2.0)),
    ));
    let after = content_numbers(&app.draw_frame(frame_at(20)));

    assert_eq!((before, after), (vec![8, 9], vec![11, 11]));
}

struct HeightFromShade {
    shade: Reactive<u8>,
}

impl Leaf<Action> for HeightFromShade {
    fn measure(&self) -> Size {
        Size::new(10.0, f32::from(self.shade.get()) / 10.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}
}

fn growing_inner_layer(values: &Values) -> View<Action> {
    column((
        presses(),
        column((
            column((leaf(
                "growing",
                HeightFromShade {
                    shade: values.shade,
                },
            ),))
            .named("inner layer")
            .layer(LayerKind::ScrolledContent),
            column(())
                .style(sized(10.0, 10.0))
                .draw(fill_box)
                .named("below"),
        ))
        .named("outer layer")
        .style(placed_at(0.0, 20.0, sized(40.0, 60.0)))
        .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_layer_inside_a_layer_that_grows_raises_the_outer_layer_s_content_number() {
    let mut app = started_app(growing_inner_layer, Size::new(100.0, 100.0));
    let before = content_numbers(&app.draw_frame(frame_at(0)));
    press_at(&mut app, 10, SHADE_AT);
    let after = content_numbers(&app.draw_frame(frame_at(20)));

    assert_eq!((before, after), (vec![8, 11, 10], vec![8, 16, 15]));
}

fn button_in_an_animation_at_rest(_: &logged_app::Values) -> View<Logged> {
    let still = Goal {
        place: 0.0,
        motion: Motion::Coast(CoastTimes {
            time_constant_millis: 300,
        }),
    };
    let place = animated("place", Reactive::new("goal", still), 0.1);
    column((
        column(()).style(sized(10.0, 30.0)),
        animation(
            place,
            |_| GroupNumbers::NONE,
            described_button("button", "button", sized(60.0, 20.0)),
        ),
    ))
}

#[test]
fn a_view_in_an_animation_at_rest_is_described_in_its_place_before_the_next_frame_is_drawn() {
    let mut app = logged_app::started(button_in_an_animation_at_rest, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());

    assert_eq!(
        place_of(&app, ControlId::new("button", 0)),
        rect(0.0, 30.0, 60.0, 20.0)
    );
}
