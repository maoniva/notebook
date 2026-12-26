use drawing::{Colour, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, Frame, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    GroupNumbers, KitApp, KitParts, LayerKind, LayersOff, Placing, Style, View, column, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::{
    drawn, drawn_layers, fill_box, kit_app_with_every_layer_on, kit_app_with_the_kit_s_own_layers,
    mouse,
};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Shade,
    HideTheSecondBox,
    Move,
    OpenTheOverlay,
}

#[derive(Clone, Debug)]
struct Model {
    kind: LayerKind,
    shade: u8,
    second_box_shown: bool,
    offset: f32,
    overlay_open: bool,
}

#[derive(Clone, Copy)]
struct Values {
    kind: LayerKind,
    shade: Reactive<u8>,
    second_box_shown: Reactive<bool>,
    offset: Reactive<f32>,
    overlay_open: Reactive<bool>,
}

fn make_values(model: &Model) -> Values {
    Values {
        kind: model.kind,
        shade: Reactive::new("shade", model.shade),
        second_box_shown: Reactive::new("second box shown", model.second_box_shown),
        offset: Reactive::new("offset", model.offset),
        overlay_open: Reactive::new("overlay open", model.overlay_open),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.shade.set(model.shade);
    values.second_box_shown.set(model.second_box_shown);
    values.offset.set(model.offset);
    values.overlay_open.set(model.overlay_open);
}

const fn apply(mut model: Model, change: Change) -> Model {
    match change {
        Change::Shade => model.shade = 200,
        Change::HideTheSecondBox => model.second_box_shown = false,
        Change::Move => model.offset = 30.0,
        Change::OpenTheOverlay => model.overlay_open = true,
    }
    model
}

const CHANGES: [Change; 4] = [
    Change::Shade,
    Change::HideTheSecondBox,
    Change::Move,
    Change::OpenTheOverlay,
];

fn change_at_a_press(_: &Model, event: &HostEvent) -> Option<Change> {
    let HostEventKind::Pointer(pointer) = &event.kind else {
        return None;
    };
    CHANGES
        .into_iter()
        .zip([0.5, 1.5, 2.5, 3.5])
        .find_map(|(change, end)| (pointer.position.x < end).then_some(change))
}

const fn placed_at(x: f32, y: f32, style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..style
    }
}

fn boxes_in_a_layer(values: &Values) -> View<Change> {
    column((
        column(()).style(sized(10.0, 10.0)).draw(fill_box),
        column((
            column(())
                .style(sized(20.0, 20.0))
                .fill_from(values.shade, |shade, _| Some(Colour::opaque(*shade, 0, 0))),
            shown_when(values.second_box_shown, "second box", (), |()| {
                column(()).style(sized(40.0, 20.0)).draw(fill_box)
            }),
        ))
        .style(placed_at(20.0, 30.0, sized(40.0, 40.0)))
        .layer(values.kind)
        .group_numbers_from(values.offset, |offset| GroupNumbers {
            offset: Vector::new(*offset, 0.0),
            ..GroupNumbers::NONE
        }),
    ))
    .overlay(values.overlay_open, "box over everything", (), |()| {
        column((column(())
            .style(placed_at(50.0, 100.0, sized(30.0, 30.0)))
            .draw(fill_box),))
    })
}

fn started_app(kind: LayerKind, layers_off: LayersOff) -> KitApp<Model, Values, Change> {
    let mut app = app_showing(boxes_in_a_layer, kind).with_layers_off(layers_off);
    app.handle_event(started_at_height(200.0));
    app
}

fn started_at_height(height: f32) -> HostEvent {
    at(
        0,
        HostEventKind::Started(state(Size::new(200.0, height), 1.0)),
    )
}

fn app_showing(
    root: fn(&Values) -> View<Change>,
    kind: LayerKind,
) -> KitApp<Model, Values, Change> {
    set_check_switch(CheckSwitch::On);
    kit_app_with_every_layer_on(parts_showing(root, kind))
}

fn parts_showing(
    root: fn(&Values) -> View<Change>,
    kind: LayerKind,
) -> KitParts<Model, Values, Change> {
    KitParts {
        model: Model {
            kind,
            shade: 100,
            second_box_shown: true,
            offset: 0.0,
            overlay_open: false,
        },
        make_values,
        stamp_values,
        root,
        apply,
        other_events: change_at_a_press,
        keeps_last_frame: never_kept,
    }
}

fn frame_after(app: &mut KitApp<Model, Values, Change>, millis: u64, change: Change) -> Frame {
    let x = match change {
        Change::Shade => 0.0,
        Change::HideTheSecondBox => 1.0,
        Change::Move => 2.0,
        Change::OpenTheOverlay => 3.0,
    };
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, 199.0)),
    ));
    app.draw_frame(frame_at(millis + 1))
}

fn only_layer(frame: &Frame) -> Layer {
    let layers = drawn_layers(frame);
    assert_eq!(layers.len(), 1);
    layers[0].1
}

fn covered_rects(frame: &Frame) -> Vec<Rect> {
    drawn_layers(frame)
        .into_iter()
        .map(|(_, layer)| layer.covered)
        .collect()
}

const KINDS_INSIDE_THE_ROOT: [LayerKind; 4] = [
    LayerKind::ScrolledContent,
    LayerKind::LeafContent,
    LayerKind::Pane,
    LayerKind::Animation,
];

#[test]
fn a_view_of_a_kind_that_is_off_draws_its_group_with_no_key_and_counts_in_the_layer_around_it() {
    for kind in KINDS_INSIDE_THE_ROOT {
        let on = started_app(kind, LayersOff::NONE).draw_frame(frame_at(0));
        let mut app = started_app(kind, LayersOff::of(&[kind]));
        let first = app.draw_frame(frame_at(0));
        let again = app.draw_frame(frame_at(5));
        let shaded = frame_after(&mut app, 10, Change::Shade);
        let hidden = frame_after(&mut app, 20, Change::HideTheSecondBox);
        let moved = frame_after(&mut app, 30, Change::Move);

        assert_eq!(
            covered_rects(&on),
            [rect(0.0, 0.0, 10.0, 10.0), rect(0.0, 0.0, 40.0, 40.0)],
            "{kind:?} on"
        );
        assert_eq!(drawn(&on), drawn(&first), "{kind:?}");
        let layers = [&first, &again, &shaded, &hidden, &moved].map(only_layer);
        assert_eq!(
            layers.map(|layer| layer.covered),
            [
                rect(0.0, 0.0, 60.0, 70.0),
                rect(0.0, 0.0, 60.0, 70.0),
                rect(0.0, 0.0, 60.0, 70.0),
                rect(0.0, 0.0, 40.0, 50.0),
                rect(0.0, 0.0, 70.0, 50.0),
            ],
            "{kind:?} off"
        );
        assert_eq!(
            layers[0].content_number, layers[1].content_number,
            "{kind:?} off, with nothing changed"
        );
        assert!(
            layers[1..]
                .windows(2)
                .all(|pair| pair[0].content_number < pair[1].content_number),
            "{kind:?} off, with a change in each frame: {layers:?}"
        );
    }
}

#[test]
fn a_view_of_a_kind_that_is_on_keeps_its_layer_while_another_kind_is_off() {
    let mut app = started_app(LayerKind::Pane, LayersOff::of(&[LayerKind::Animation]));

    assert_eq!(
        covered_rects(&app.draw_frame(frame_at(0))),
        [rect(0.0, 0.0, 10.0, 10.0), rect(0.0, 0.0, 40.0, 40.0)]
    );
}

#[test]
fn an_overlay_draws_into_the_root_s_layer_while_overlays_are_off() {
    let mut app = started_app(LayerKind::Pane, LayersOff::of(&[LayerKind::Overlay]));
    let before = drawn_layers(&app.draw_frame(frame_at(0)));
    let after = drawn_layers(&frame_after(&mut app, 10, Change::OpenTheOverlay));

    assert_eq!((before.len(), after.len()), (2, 2));
    assert_eq!(before[0].1.covered, rect(0.0, 0.0, 10.0, 10.0));
    assert_eq!(after[0].1.covered, rect(0.0, 0.0, 80.0, 130.0));
    assert_ne!(before[0].1.content_number, after[0].1.content_number);
    assert_eq!(before[1], after[1]);
}

#[test]
fn with_the_root_off_the_layers_inside_it_and_the_overlay_s_stay() {
    let mut app = started_app(LayerKind::Pane, LayersOff::of(&[LayerKind::Root]));
    app.draw_frame(frame_at(0));

    assert_eq!(
        covered_rects(&frame_after(&mut app, 10, Change::OpenTheOverlay)),
        [rect(0.0, 0.0, 40.0, 40.0), rect(50.0, 100.0, 30.0, 30.0)]
    );
}

#[test]
fn an_app_starts_with_the_layers_of_animations_and_overlays_alone_since_the_kit_has_taken_the_others_off()
 {
    for kind in KINDS_INSIDE_THE_ROOT {
        let covered = match kind {
            LayerKind::Animation => vec![rect(0.0, 0.0, 40.0, 40.0), rect(50.0, 100.0, 30.0, 30.0)],
            _ => vec![rect(50.0, 100.0, 30.0, 30.0)],
        };
        let mut app = kit_app_with_the_kit_s_own_layers(parts_showing(boxes_in_a_layer, kind));
        app.handle_event(started_at_height(200.0));
        app.draw_frame(frame_at(0));

        assert_eq!(
            covered_rects(&frame_after(&mut app, 10, Change::OpenTheOverlay)),
            covered,
            "{kind:?}"
        );
    }
}

#[test]
fn kinds_are_turned_off_and_on_beside_those_the_kit_has_taken_off() {
    let off = LayersOff::TAKEN_OFF
        .and(&[LayerKind::Animation, LayerKind::Overlay])
        .but(&[LayerKind::Animation]);

    assert_eq!(
        off,
        LayersOff::of(&[
            LayerKind::Root,
            LayerKind::ScrolledContent,
            LayerKind::LeafContent,
            LayerKind::Pane,
            LayerKind::Overlay
        ])
    );
    assert_eq!(
        LayersOff::TAKEN_OFF.but(&[
            LayerKind::Root,
            LayerKind::ScrolledContent,
            LayerKind::LeafContent,
            LayerKind::Pane
        ]),
        LayersOff::NONE
    );
}

#[test]
fn with_every_kind_off_a_frame_holds_no_layer_group_and_shows_the_same() {
    let frame_with = |layers_off| {
        let mut app = started_app(LayerKind::Pane, layers_off);
        app.draw_frame(frame_at(0));
        frame_after(&mut app, 10, Change::OpenTheOverlay)
    };
    let (on, off) = (
        frame_with(LayersOff::NONE),
        frame_with(LayersOff::EVERY_KIND),
    );

    assert_eq!((drawn_layers(&on).len(), drawn_layers(&off).len()), (3, 0));
    assert_eq!(drawn(&on), drawn(&off));
}

fn tall_card_inside_a_layer(values: &Values) -> View<Change> {
    let card = column((
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
        column(()).style(sized(100.0, 100.0)).draw(fill_box),
    ))
    .style(sized(100.0, 300.0))
    .draw(fill_box)
    .layer(values.kind);
    column((column((card,))
        .style(placed_at(0.0, 0.0, sized(100.0, 300.0)))
        .layer(LayerKind::LeafContent),))
}

#[test]
fn a_view_that_comes_into_or_goes_out_of_sight_in_an_off_layer_raises_the_content_number_of_the_one_around_it()
 {
    let mut app = app_showing(tall_card_inside_a_layer, LayerKind::ScrolledContent)
        .with_layers_off(LayersOff::of(&[LayerKind::ScrolledContent]));
    app.handle_event(started_at_height(150.0));
    let mut around = vec![drawn_layers(&app.draw_frame(frame_at(0)))[1].1];
    for (millis, height) in [(10, 160.0), (20, 400.0), (30, 410.0), (40, 150.0)] {
        app.handle_event(at(
            millis,
            HostEventKind::StateChanged(state(Size::new(200.0, height), 1.0)),
        ));
        around.push(drawn_layers(&app.draw_frame(frame_at(millis + 5)))[1].1);
    }

    let raised: Vec<bool> = around
        .windows(2)
        .map(|pair| pair[1].content_number > pair[0].content_number)
        .collect();
    assert_eq!(raised, [false, true, false, true]);
}
