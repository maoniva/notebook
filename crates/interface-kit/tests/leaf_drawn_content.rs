use std::cell::Cell;

use drawing::{Colour, DisplayItem, DisplayList, Layer};
use geometry::{Point, Rect, Size, Vector, pixels_from_whole_usize};
use host_contract::{
    App, EventOutcome, Frame, HitKind, HostEvent, HostEventKind, HostTime, PointerEvent,
    PointerPhase,
};
use interface_kit::{
    DrawContext, DrawnContent, GroupNumbers, KitApp, KitParts, LayerKind, LayersOff, Leaf,
    LeafContext, Placing, Style, View, column, leaf, shown_when,
};
use reactive_values::{CheckSwitch, Reactive, Readable, set_check_switch};

use crate::support::{drawn_layers, fill_box, mouse};
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq)]
struct LeafMoves {
    view_right: f32,
    content_up: f32,
}

#[derive(Clone, Debug)]
struct Model {
    drawn_from: f32,
    shade: u8,
    look_shade: u8,
    leaf_moves: LeafMoves,
    shown: bool,
}

const START: Model = Model {
    drawn_from: 0.0,
    shade: 100,
    look_shade: 0,
    leaf_moves: LeafMoves {
        view_right: 0.0,
        content_up: 0.0,
    },
    shown: true,
};

#[derive(Clone, Copy)]
struct Values {
    drawn_from: Reactive<f32>,
    shade: Reactive<u8>,
    look_shade: Reactive<u8>,
    leaf_moves: Reactive<LeafMoves>,
    shown: Reactive<bool>,
}

fn make_values(model: &Model) -> Values {
    Values {
        drawn_from: Reactive::new("drawn from", model.drawn_from),
        shade: Reactive::new("shade", model.shade),
        look_shade: Reactive::new("look shade", model.look_shade),
        leaf_moves: Reactive::new("leaf moves", model.leaf_moves),
        shown: Reactive::new("shown", model.shown),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.drawn_from.set(model.drawn_from);
    values.shade.set(model.shade);
    values.look_shade.set(model.look_shade);
    values.leaf_moves.set(model.leaf_moves);
    values.shown.set(model.shown);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    DrawFurtherDown,
    Shade,
    ShadeTheLook,
    MoveOutOfSight,
    MoveBack,
    Toggle,
    ScrollTheContent,
    DrawFromTheTop,
}

const CHANGES: [Change; 8] = [
    Change::DrawFurtherDown,
    Change::Shade,
    Change::ShadeTheLook,
    Change::MoveOutOfSight,
    Change::MoveBack,
    Change::Toggle,
    Change::ScrollTheContent,
    Change::DrawFromTheTop,
];

const fn apply(mut model: Model, change: Change) -> Model {
    match change {
        Change::DrawFurtherDown => model.drawn_from += 100.0,
        Change::Shade => model.shade += 1,
        Change::ShadeTheLook => model.look_shade += 1,
        Change::MoveOutOfSight => model.leaf_moves.view_right = 500.0,
        Change::MoveBack => model.leaf_moves.view_right = 0.0,
        Change::Toggle => model.shown = !model.shown,
        Change::ScrollTheContent => model.leaf_moves.content_up += 150.25,
        Change::DrawFromTheTop => model.drawn_from = 0.0,
    }
    model
}

fn press_x_of(change: Change) -> f32 {
    let place = CHANGES.iter().position(|other| *other == change);
    pixels_from_whole_usize(place.expect("every change is in the list"))
}

fn change_at_a_press(_: &Model, event: &HostEvent) -> Option<Change> {
    let HostEventKind::Pointer(pointer) = &event.kind else {
        return None;
    };
    (CHANGES.into_iter()).find(|change| pointer.position.x <= press_x_of(*change))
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

    fn frame_at_scale(&mut self, scale: f32) -> Frame {
        self.millis += 10;
        self.kit.handle_event(at(
            self.millis,
            HostEventKind::StateChanged(state(Size::new(100.0, 100.0), scale)),
        ));
        self.frame()
    }

    fn frame_after(&mut self, change: Change) -> Frame {
        self.millis += 10;
        self.kit.handle_event(at(
            self.millis,
            HostEventKind::Pointer(mouse(PointerPhase::Down, press_x_of(change), 99.0)),
        ));
        self.frame()
    }
}

const LONG_LEAF_ENDS_AT: f32 = 1000.0;

thread_local! {
    static POINTER_TAKEN_AT: Cell<Option<Point>> = const { Cell::new(None) };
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
        let drawn_rows = [0.0, 100.0, 200.0]
            .into_iter()
            .filter(|row_top| y + row_top < LONG_LEAF_ENDS_AT);
        for row_top in drawn_rows {
            display_list.push(DisplayItem::FillRect {
                rect: rect(x, y + row_top, PLANTED_WIDTH.get(), 90.0),
                colour: Colour::opaque(self.shade.get(), 0, 0),
            });
        }
    }

    fn takes_pointer(&self) -> bool {
        true
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        _: HostTime,
        _: &mut LeafContext<'_, Change>,
    ) -> EventOutcome {
        POINTER_TAKEN_AT.set(Some(pointer.position));
        EventOutcome::Ignored
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        (point == Point::new(40.0, 60.0)).then_some(HitKind::Text)
    }

    fn drawn_content(&self, _: &DrawContext) -> Option<DrawnContent> {
        (self.says == Says::ItsDrawnContent).then(|| DrawnContent {
            covered: self.covered(),
            content_identity: u64::from(u8::MAX - self.shade.get()),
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
        .group_numbers_from(values.leaf_moves, |moves| GroupNumbers {
            offset: Vector::new(moves.view_right, 0.0),
            content_offset: Vector::new(0.0, -moves.content_up),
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

fn numbers_of_the_one_layer(app: &mut DrivenApp, change: Change) -> [u64; 4] {
    [
        app.frame(),
        app.frame(),
        app.frame_after(change),
        app.frame(),
    ]
    .map(|frame| {
        let layers = drawn_layers(&frame);
        assert_eq!(layers.len(), 1);
        layers[0].1.content_number
    })
}

fn assert_only_the_change_gives_another_number(numbers: [u64; 4]) {
    assert_eq!(numbers[0], numbers[1]);
    assert_ne!(numbers[1], numbers[2]);
    assert_eq!(numbers[2], numbers[3]);
}

fn tall_box_over(page: View<Change>, values: &Values) -> View<Change> {
    page.overlay(values.shown, "tall box over everything", (), |()| {
        column((column(())
            .style(placed_at_the_corner(sized(50.0, 450.0)))
            .draw(fill_box),))
    })
}

#[test]
fn a_leaf_in_the_root_raises_its_number_where_an_overlay_drawn_in_its_layer_covers_more() {
    let mut app = DrivenApp::showing(
        |values| tall_box_over(long_leaf_page(values), values),
        LayersOff::of(&[LayerKind::LeafContent, LayerKind::Overlay]),
    );

    assert_only_the_change_gives_another_number(numbers_of_the_one_layer(
        &mut app,
        Change::DrawFurtherDown,
    ));
}

#[test]
fn a_leaf_in_an_overlay_raises_the_root_s_number_where_an_overlay_above_it_covers_more() {
    let mut app = DrivenApp::showing(
        |values| {
            let below = column(()).overlay(
                values.shown,
                "long leaf over everything",
                *values,
                |values| long_leaf_page(&values),
            );
            tall_box_over(below, values)
        },
        LayersOff::of(&[LayerKind::LeafContent, LayerKind::Overlay]),
    );

    assert_only_the_change_gives_another_number(numbers_of_the_one_layer(
        &mut app,
        Change::DrawFurtherDown,
    ));
}

#[test]
fn a_leaf_in_an_overlay_that_is_off_too_raises_the_root_s_number_as_it_covers_another_part() {
    let mut app = DrivenApp::showing(
        long_leaf_in_an_overlay_over_a_tall_card,
        LayersOff::of(&[LayerKind::LeafContent, LayerKind::Overlay]),
    );

    assert_only_the_change_gives_another_number(numbers_of_the_one_layer(
        &mut app,
        Change::DrawFurtherDown,
    ));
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

#[test]
fn a_change_of_scale_raises_the_number_of_a_leaf_that_says_what_it_drew() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    let before = leaf_s_layer(&app.frame());
    let after = leaf_s_layer(&app.frame_at_scale(2.0));

    assert!(after.content_number > before.content_number);
}

#[test]
fn a_view_that_comes_or_goes_beside_a_leaf_that_says_what_it_drew_raises_their_layer_s_number() {
    let mut app = DrivenApp::showing(
        |values| {
            column((
                long_leaf_in_its_layer(values, Says::ItsDrawnContent),
                shown_when(values.shown, "box shown", (), |()| {
                    column(())
                        .style(placed_at_the_corner(sized(20.0, 20.0)))
                        .draw(fill_box)
                }),
            ))
        },
        LayersOff::of(&[LayerKind::LeafContent]),
    );
    let layers = [
        app.frame(),
        app.frame_after(Change::Toggle),
        app.frame(),
        app.frame_after(Change::Toggle),
    ]
    .map(|frame| drawn_layers(&frame)[0].1);

    assert_eq!(raises(&layers), [true, false, true]);
}

#[test]
fn a_leaf_s_content_moves_with_its_content_offset_while_its_view_and_its_layer_s_number_stay() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    let frames = [
        app.frame(),
        app.frame_after(Change::ScrollTheContent),
        app.frame_after(Change::ScrollTheContent),
    ];
    app.kit.handle_event(at(
        100,
        HostEventKind::Pointer(mouse(PointerPhase::Move, 40.0, 60.0)),
    ));

    assert_eq!(
        frames
            .each_ref()
            .map(|frame| drawn_fills(frame)[0].1.origin.y),
        [0.0, -150.0, -301.0],
        "on whole device pixels at a scale of 1"
    );
    let layers = frames.each_ref().map(leaf_s_layer);
    assert_eq!(
        layers.map(|layer| layer.covered),
        [rect(0.0, 0.0, 100.0, 300.0); 3]
    );
    assert_eq!(raises(&layers), [false, false]);
    assert_eq!(POINTER_TAKEN_AT.get(), Some(Point::new(40.0, 60.0)));
    assert_eq!(app.kit.hit_kind(Point::new(40.0, 60.0)), HitKind::Text);
}

#[test]
fn a_content_offset_with_the_leaf_s_layer_off_moves_what_it_covers_and_raises_the_number_around_it()
{
    let mut app = DrivenApp::showing(
        long_leaf_on_a_tall_card,
        LayersOff::of(&[LayerKind::LeafContent]),
    );
    let layers = [
        app.frame(),
        app.frame_after(Change::ScrollTheContent),
        app.frame(),
    ]
    .map(|frame| drawn_layers(&frame)[1].1);

    assert_eq!(
        layers.map(|layer| layer.covered),
        [
            rect(0.0, 0.0, 100.0, 350.0),
            rect(0.0, -150.0, 100.0, 500.0),
            rect(0.0, -150.0, 100.0, 500.0),
        ]
    );
    assert_eq!(raises(&layers), [true, false]);
}

#[test]
fn a_look_around_a_leaf_whose_content_is_moved_is_refused() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    app.frame_after(Change::ScrollTheContent);

    let message = crate::panic_message(|| {
        app.frame_after(Change::ShadeTheLook);
    });

    assert_eq!(
        message,
        "the view `long leaf` draws around a leaf whose content is moved from it: give the look to a view around it"
    );
}

#[test]
fn a_leaf_that_draws_nothing_of_a_part_of_its_content_keeps_its_number_as_it_draws_again() {
    let mut app = DrivenApp::showing(long_leaf_page, LayersOff::NONE);
    app.frame();
    for _ in 0..9 {
        app.frame_after(Change::DrawFurtherDown);
    }
    let layers = [
        app.frame(),
        app.frame_after(Change::DrawFurtherDown),
        app.frame_after(Change::DrawFromTheTop),
    ];

    assert_eq!(drawn_fills(&layers[1]), []);
    assert_eq!(raises(&layers.each_ref().map(leaf_s_layer)), [false, false]);
}
