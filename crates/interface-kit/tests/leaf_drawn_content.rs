use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{App, Frame, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    DrawContext, DrawnContent, GroupNumbers, KitApp, KitParts, LayerKind, LayersOff, Leaf, Placing,
    Style, View, column, leaf, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch};

use crate::support::{drawn_layers, fill_box, mouse};
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Debug)]
struct Model {
    drawn_from: f32,
    shade: u8,
    look_shade: u8,
    offset: f32,
    shown: bool,
}

const START: Model = Model {
    drawn_from: 0.0,
    shade: 100,
    look_shade: 0,
    offset: 0.0,
    shown: true,
};

#[derive(Clone, Copy)]
struct Values {
    drawn_from: Reactive<f32>,
    shade: Reactive<u8>,
    look_shade: Reactive<u8>,
    offset: Reactive<f32>,
    shown: Reactive<bool>,
}

fn make_values(model: &Model) -> Values {
    Values {
        drawn_from: Reactive::new("drawn from", model.drawn_from),
        shade: Reactive::new("shade", model.shade),
        look_shade: Reactive::new("look shade", model.look_shade),
        offset: Reactive::new("offset", model.offset),
        shown: Reactive::new("shown", model.shown),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.drawn_from.set(model.drawn_from);
    values.shade.set(model.shade);
    values.look_shade.set(model.look_shade);
    values.offset.set(model.offset);
    values.shown.set(model.shown);
}

#[derive(Clone, Copy, Debug)]
enum Change {
    DrawFurtherDown,
    Shade,
    ShadeTheLook,
    MoveOutOfSight,
    MoveBack,
    Toggle,
}

const CHANGES: [Change; 6] = [
    Change::DrawFurtherDown,
    Change::Shade,
    Change::ShadeTheLook,
    Change::MoveOutOfSight,
    Change::MoveBack,
    Change::Toggle,
];

const fn apply(mut model: Model, change: Change) -> Model {
    match change {
        Change::DrawFurtherDown => model.drawn_from += 100.0,
        Change::Shade => model.shade += 1,
        Change::ShadeTheLook => model.look_shade += 1,
        Change::MoveOutOfSight => model.offset = 500.0,
        Change::MoveBack => model.offset = 0.0,
        Change::Toggle => model.shown = !model.shown,
    }
    model
}

fn change_at_a_press(_: &Model, event: &HostEvent) -> Option<Change> {
    let HostEventKind::Pointer(pointer) = &event.kind else {
        return None;
    };
    CHANGES
        .into_iter()
        .zip([0.5, 1.5, 2.5, 3.5, 4.5, 5.5])
        .find_map(|(change, end)| (pointer.position.x < end).then_some(change))
}

struct DrivenApp {
    kit: KitApp<Model, Values, Change>,
    millis: u64,
}

impl DrivenApp {
    fn showing(root: fn(&Values) -> View<Change>, layers_off: LayersOff) -> Self {
        set_check_switch(CheckSwitch::On);
        let mut kit = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
            model: START,
            make_values,
            stamp_values,
            root,
            apply,
            other_events: change_at_a_press,
            keeps_last_frame: never_kept,
        })
        .with_layers_off(layers_off);
        kit.handle_event(at(
            0,
            HostEventKind::Started(state(Size::new(100.0, 100.0), 1.0)),
        ));
        Self { kit, millis: 0 }
    }

    fn frame(&mut self) -> Frame {
        self.millis += 10;
        self.kit.draw_frame(frame_at(self.millis))
    }

    fn frame_after(&mut self, change: Change) -> Frame {
        self.millis += 10;
        let x = match change {
            Change::DrawFurtherDown => 0.0,
            Change::Shade => 1.0,
            Change::ShadeTheLook => 2.0,
            Change::MoveOutOfSight => 3.0,
            Change::MoveBack => 4.0,
            Change::Toggle => 5.0,
        };
        self.kit.handle_event(at(
            self.millis,
            HostEventKind::Pointer(mouse(PointerPhase::Down, x, 99.0)),
        ));
        self.frame()
    }
}

thread_local! {
    static PLANTED_WIDTH: Cell<f32> = const { Cell::new(100.0) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Says {
    ItsDrawnContent,
    Nothing,
}

struct LongLeaf {
    drawn_from: Reactive<f32>,
    shade: Reactive<u8>,
    says: Says,
}

impl LongLeaf {
    const fn of(values: &Values, says: Says) -> Self {
        Self {
            drawn_from: values.drawn_from,
            shade: values.shade,
            says,
        }
    }

    fn covered(&self) -> Rect {
        rect(0.0, self.drawn_from.get(), 100.0, 300.0)
    }
}

impl Leaf<Change> for LongLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 100.0)
    }

    fn draw(&self, _: &DrawContext, display_list: &mut DisplayList) {
        let Point { x, y } = self.covered().origin;
        for row_top in [0.0, 100.0, 200.0] {
            display_list.push(DisplayItem::FillRect {
                rect: rect(x, y + row_top, PLANTED_WIDTH.get(), 90.0),
                colour: Colour::opaque(self.shade.get(), 0, 0),
            });
        }
    }

    fn drawn_content(&self, _: &DrawContext) -> Option<DrawnContent> {
        (self.says == Says::ItsDrawnContent).then(|| DrawnContent {
            covered: self.covered(),
            content_number: u64::from(u8::MAX - self.shade.get()),
        })
    }
}

const fn placed_at_the_corner(style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..style
    }
}

fn long_leaf_in_its_layer(values: &Values, says: Says) -> View<Change> {
    leaf("long leaf", LongLeaf::of(values, says))
        .fill_from(values.look_shade, |shade, _| {
            (*shade > 0).then_some(Colour::opaque(0, *shade, 0))
        })
        .layer(LayerKind::LeafContent)
        .group_numbers_from(values.offset, |offset| GroupNumbers {
            offset: Vector::new(*offset, 0.0),
            ..GroupNumbers::NONE
        })
        .style(sized(100.0, 100.0))
}

fn long_leaf_page(values: &Values) -> View<Change> {
    column((long_leaf_in_its_layer(values, Says::ItsDrawnContent),))
}

fn leaf_s_layer(frame: &Frame) -> Layer {
    let layers = drawn_layers(frame);
    assert_eq!(layers.len(), 2, "the root's layer and the leaf's");
    layers[1].1
}

fn raises(frames: &[Layer]) -> Vec<bool> {
    frames
        .windows(2)
        .map(|pair| {
            assert!(
                pair[1].content_number >= pair[0].content_number,
                "{frames:?}"
            );
            pair[1].content_number > pair[0].content_number
        })
        .collect()
}

#[test]
fn a_leaf_s_layer_covers_what_the_leaf_says_and_keeps_its_content_number_while_only_that_moves() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    let first = app.frame();
    let further_down = app.frame_after(Change::DrawFurtherDown);
    let shaded = app.frame_after(Change::Shade);
    let again = app.frame();

    let row_tops = |frame: &Frame| -> Vec<f32> {
        (drawn_fills(frame).into_iter())
            .map(|(_, rect)| rect.origin.y)
            .collect()
    };
    assert_eq!(row_tops(&first), [0.0, 100.0, 200.0]);
    assert_eq!(row_tops(&further_down), [100.0, 200.0, 300.0]);
    let layers = [&first, &further_down, &shaded, &again].map(leaf_s_layer);
    assert_eq!(
        layers.map(|layer| layer.covered),
        [
            rect(0.0, 0.0, 100.0, 300.0),
            rect(0.0, 100.0, 100.0, 300.0),
            rect(0.0, 100.0, 100.0, 300.0),
            rect(0.0, 100.0, 100.0, 300.0),
        ]
    );
    assert_eq!(raises(&layers), [false, true, false]);
}

#[test]
fn a_leaf_that_says_nothing_covers_its_view_and_raises_the_number_with_each_value_its_drawing_read()
{
    let mut app = DrivenApp::showing(
        |values| column((long_leaf_in_its_layer(values, Says::Nothing),)),
        LayersOff::NONE,
    );
    let layers = [
        app.frame(),
        app.frame_after(Change::DrawFurtherDown),
        app.frame_after(Change::Shade),
        app.frame(),
    ]
    .map(|frame| leaf_s_layer(&frame));

    assert_eq!(
        layers.map(|layer| layer.covered),
        [rect(0.0, 0.0, 100.0, 100.0); 4]
    );
    assert_eq!(raises(&layers), [true, true, false]);
}

#[test]
fn what_the_view_draws_around_the_leaf_covers_the_view_and_counts_in_the_content_number() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    for _ in 0..4 {
        app.frame_after(Change::DrawFurtherDown);
    }
    let layers = [
        app.frame(),
        app.frame_after(Change::ShadeTheLook),
        app.frame_after(Change::ShadeTheLook),
        app.frame_after(Change::DrawFurtherDown),
    ]
    .map(|frame| leaf_s_layer(&frame));

    assert_eq!(
        layers.map(|layer| layer.covered),
        [
            rect(0.0, 400.0, 100.0, 300.0),
            rect(0.0, 0.0, 100.0, 700.0),
            rect(0.0, 0.0, 100.0, 700.0),
            rect(0.0, 0.0, 100.0, 800.0),
        ]
    );
    assert_eq!(raises(&layers[..3]), [true, true]);
    assert_eq!(raises(&layers[2..]), [true], "rows went under the look");
}

#[test]
fn a_change_of_the_content_while_the_leaf_is_out_of_sight_raises_the_number_as_it_comes_back() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    let layers = [
        app.frame(),
        app.frame_after(Change::MoveOutOfSight),
        app.frame_after(Change::MoveBack),
        app.frame_after(Change::MoveOutOfSight),
        app.frame_after(Change::Shade),
        app.frame_after(Change::MoveBack),
    ]
    .map(|frame| leaf_s_layer(&frame));

    assert_eq!(
        [layers[0], layers[1], layers[2]].map(|layer| layer.covered),
        [
            rect(0.0, 0.0, 100.0, 300.0),
            rect(0.0, 0.0, 0.0, 0.0),
            rect(0.0, 0.0, 100.0, 300.0),
        ]
    );
    assert_eq!(raises(&layers), [false, false, false, false, true]);
}

#[test]
fn a_leaf_mounted_again_under_the_same_key_has_a_number_above_those_it_had() {
    let mut app = DrivenApp::showing(
        |values| {
            column((shown_when(
                values.shown,
                "long leaf shown",
                *values,
                |values| long_leaf_in_its_layer(&values, Says::ItsDrawnContent),
            ),))
        },
        LayersOff::NONE,
    );
    let before = leaf_s_layer(&app.frame());
    assert_eq!(drawn_layers(&app.frame_after(Change::Toggle)).len(), 1);
    let after = leaf_s_layer(&app.frame_after(Change::Toggle));

    assert_eq!(before.key, after.key);
    assert!(after.content_number > before.content_number);
}

#[test]
fn a_leaf_with_actions_of_its_own_says_what_it_covers_across_the_boundary() {
    let mut app = DrivenApp::showing(
        |values| {
            column((
                long_leaf_in_its_layer(values, Says::ItsDrawnContent).map_actions(|change| change),
            ))
        },
        LayersOff::NONE,
    );

    assert_eq!(
        leaf_s_layer(&app.frame()).covered,
        rect(0.0, 0.0, 100.0, 300.0)
    );
}

fn long_leaf_on_a_tall_card(values: &Values) -> View<Change> {
    column((
        column((long_leaf_in_its_layer(values, Says::ItsDrawnContent),))
            .named("card")
            .style(placed_at_the_corner(sized(100.0, 350.0)))
            .draw(fill_box)
            .layer(LayerKind::Pane),
    ))
}

#[test]
fn a_leaf_that_covers_another_part_inside_what_the_layer_around_it_covers_raises_that_one_s_number()
{
    let around = |layers_off| {
        let mut app = DrivenApp::showing(long_leaf_on_a_tall_card, layers_off);
        [
            app.frame(),
            app.frame_after(Change::DrawFurtherDown),
            app.frame(),
            app.frame_after(Change::Shade),
        ]
        .map(|frame| drawn_layers(&frame)[1].1)
    };
    let (on, off) = (
        around(LayersOff::NONE),
        around(LayersOff::of(&[LayerKind::LeafContent])),
    );

    assert_eq!(raises(&on), [false, false, false]);
    assert_eq!(
        off.map(|layer| layer.covered),
        [
            rect(0.0, 0.0, 100.0, 350.0),
            rect(0.0, 0.0, 100.0, 400.0),
            rect(0.0, 0.0, 100.0, 400.0),
            rect(0.0, 0.0, 100.0, 400.0),
        ]
    );
    assert_eq!(raises(&off), [true, false, true]);
}

#[test]
fn a_leaf_alone_in_the_layer_around_it_keeps_that_one_s_number_while_it_covers_another_part() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::of(&[LayerKind::LeafContent]));
    let layers = [
        app.frame(),
        app.frame_after(Change::DrawFurtherDown),
        app.frame_after(Change::Shade),
    ]
    .map(|frame| {
        let layers = drawn_layers(&frame);
        assert_eq!(layers.len(), 1);
        layers[0].1
    });

    assert_eq!(
        layers.map(|layer| layer.covered),
        [
            rect(0.0, 0.0, 100.0, 300.0),
            rect(0.0, 100.0, 100.0, 300.0),
            rect(0.0, 100.0, 100.0, 300.0),
        ]
    );
    assert_eq!(raises(&layers), [false, true]);
}

fn long_leaf_in_an_overlay_over_a_tall_card(values: &Values) -> View<Change> {
    column((column(())
        .style(placed_at_the_corner(sized(100.0, 450.0)))
        .draw(fill_box),))
    .overlay(
        values.shown,
        "long leaf over everything",
        *values,
        |values| long_leaf_page(&values),
    )
}

#[test]
fn a_leaf_in_an_overlay_that_is_off_too_raises_the_root_s_number_as_it_covers_another_part() {
    let mut app = DrivenApp::showing(
        long_leaf_in_an_overlay_over_a_tall_card,
        LayersOff::of(&[LayerKind::LeafContent, LayerKind::Overlay]),
    );
    let numbers = [
        app.frame(),
        app.frame(),
        app.frame_after(Change::DrawFurtherDown),
        app.frame(),
    ]
    .map(|frame| {
        let layers = drawn_layers(&frame);
        assert_eq!(layers.len(), 1);
        layers[0].1.content_number
    });

    assert_eq!(numbers[0], numbers[1]);
    assert_ne!(numbers[1], numbers[2]);
    assert_eq!(numbers[2], numbers[3]);
}

#[test]
fn a_leaf_that_draws_other_items_with_no_changed_read_fails_the_item_check() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    app.frame();
    PLANTED_WIDTH.set(50.0);

    let message = crate::panic_message(|| {
        app.frame();
    });

    assert_eq!(
        message,
        "the view `long leaf` drew other items, or moved, in the layer `long leaf`, whose content number did not \
         change: a read went untracked"
    );
}

#[test]
fn a_size_a_leaf_is_laid_out_at_raises_its_number() {
    let mut app = DrivenApp::showing(
        |values| {
            column((long_leaf_in_its_layer(values, Says::ItsDrawnContent)
                .style_from(values.drawn_from, |drawn_from| {
                    placed_at_the_corner(sized(100.0, 100.0 + *drawn_from))
                }),))
        },
        LayersOff::NONE,
    );
    let before = leaf_s_layer(&app.frame());
    let taller = leaf_s_layer(&app.frame_after(Change::DrawFurtherDown));

    assert!(taller.content_number > before.content_number);
}
