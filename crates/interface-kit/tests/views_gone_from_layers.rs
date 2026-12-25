use drawing::{DisplayList, Layer};
use geometry::{Point, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase, ScrollerName};
use interface_kit::{
    CoastTimes, ControlSizes, DrawContext, Goal, GroupNumbers, KitApp, KitParts, LayerKind,
    ListLook, ListRows, Motion, Placing, Property, Style, View, animated, animation, column, list,
    shown_when, views_by_key,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch};

use crate::support::{NoProps, drawn_layers, fill_box, mouse};
use crate::view_tree::{at, frame_at, never_kept, rect, sized, state};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Item {
    key: u64,
    drawn: bool,
}

const fn drawn_item(key: u64) -> Item {
    Item { key, drawn: true }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Press;

#[derive(Debug, Default)]
struct Model {
    presses: u8,
}

#[derive(Clone, Copy)]
struct Values {
    presses: Reactive<u8>,
    items: Reactive<Vec<Item>>,
    shown: Reactive<bool>,
    goal: Reactive<Goal>,
}

fn items_after(presses: u8) -> Vec<Item> {
    let mut items = vec![drawn_item(1), drawn_item(2), drawn_item(3)];
    if presses > 0 {
        items.pop();
    }
    items
}

fn goal_after(presses: u8) -> Goal {
    Goal {
        place: f64::from(presses) * 50.0,
        motion: Motion::Coast(CoastTimes {
            time_constant_millis: 300,
        }),
    }
}

fn make_values(model: &Model) -> Values {
    Values {
        presses: Reactive::new("presses", model.presses),
        items: Reactive::new("items", items_after(model.presses)),
        shown: Reactive::new("shown", model.presses == 0),
        goal: Reactive::new("goal", goal_after(model.presses)),
    }
}

fn stamp_values(model: &Model, values: &Values) {
    values.presses.set(model.presses);
    values.items.set(items_after(model.presses));
    values.shown.set(model.presses == 0);
    values.goal.set(goal_after(model.presses));
}

const fn apply(mut model: Model, _: Press) -> Model {
    model.presses += 1;
    model
}

fn any_press(_: &Model, event: &HostEvent) -> Option<Press> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => Some(Press),
        _ => None,
    }
}

fn started(root: fn(&Values) -> View<Press>, size: Size) -> KitApp<Model, Values, Press> {
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model::default(),
        make_values,
        stamp_values,
        root,
        apply,
        other_events: any_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(state(size, 1.0))));
    app
}

fn press(app: &mut KitApp<Model, Values, Press>, millis: u64) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
}

fn the_declared_layer(app: &mut KitApp<Model, Values, Press>, millis: u64) -> Option<Layer> {
    let layers = drawn_layers(&app.draw_frame(frame_at(millis)));
    assert!(layers.len() <= 2, "{layers:?}");
    layers.get(1).map(|(_, layer)| *layer)
}

fn draw_item(item: &Item, context: &DrawContext, display_list: &mut DisplayList) {
    if item.drawn {
        fill_box(context, display_list);
    }
}

fn item_view(_: u64, item: Reactive<Item>, _: NoProps) -> View<Press> {
    column(())
        .style(sized(100.0, 20.0))
        .draw_from(item, draw_item)
}

const fn item_rows() -> ListRows<Press, Item, NoProps> {
    ListRows {
        key_of: |item| item.key,
        props: NoProps,
        set_up: item_view,
        on_press: None,
        on_menu: None,
    }
}

const CARD: Style = Style {
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..sized(100.0, 300.0)
};

fn card_of_items(values: &Values) -> View<Press> {
    views_by_key("items", values.items, item_rows())
        .style(CARD)
        .draw(fill_box)
}

fn items_on_a_card(values: &Values) -> View<Press> {
    column((column((card_of_items(values),)).layer(LayerKind::Pane),))
}

fn items_on_a_card_that_is_the_layer(values: &Values) -> View<Press> {
    column((card_of_items(values).layer(LayerKind::Pane),))
}

fn card_that_loses_an_item_that_draws_nothing(values: &Values) -> View<Press> {
    let items = values.presses.map(|presses| {
        let mut items = vec![
            drawn_item(1),
            Item {
                key: 2,
                drawn: false,
            },
        ];
        if *presses > 0 {
            items.pop();
        }
        items
    });
    column((column((views_by_key("items", items, item_rows())
        .style(CARD)
        .draw(fill_box),))
    .layer(LayerKind::Pane),))
}

fn box_on_a_card(_: ()) -> View<Press> {
    column(()).style(sized(100.0, 20.0)).draw(fill_box)
}

fn card_that_shows_a_box(values: &Values) -> View<Press> {
    column((shown_when(values.shown, "box", (), box_on_a_card)
        .style(CARD)
        .draw(fill_box)
        .layer(LayerKind::Pane),))
}

fn list_whose_second_row_is_replaced(values: &Values) -> View<Press> {
    let rows = values.presses.map(|presses| {
        let second = if *presses == 0 {
            drawn_item(2)
        } else {
            Item {
                key: 4,
                drawn: false,
            }
        };
        vec![drawn_item(1), second, drawn_item(3)]
    });
    list_of(rows)
}

fn list_of(rows: impl Property<Vec<Item>>) -> View<Press> {
    list(
        "rows",
        rows,
        item_rows(),
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: ControlSizes::MOUSE,
        },
    )
}

fn content_numbers_around_a_press(root: fn(&Values) -> View<Press>) -> [u64; 2] {
    let mut app = started(root, Size::new(100.0, 400.0));
    let before = the_declared_layer(&mut app, 0).expect("a layer is declared");
    press(&mut app, 10);
    let after = the_declared_layer(&mut app, 20).expect("a layer is declared");
    assert_eq!(before.covered, after.covered);
    [before, after].map(|layer| layer.content_number)
}

#[test]
fn a_view_that_leaves_by_its_key_inside_what_its_layer_covers_raises_the_content_number() {
    for root in [items_on_a_card, items_on_a_card_that_is_the_layer] {
        let [before, after] = content_numbers_around_a_press(root);
        assert!(after > before, "{before} then {after}");
    }
}

#[test]
fn a_view_that_leaves_by_its_key_and_drew_nothing_raises_the_content_number() {
    let [before, after] =
        content_numbers_around_a_press(card_that_loses_an_item_that_draws_nothing);
    assert!(after > before, "{before} then {after}");
}

#[test]
fn a_view_that_leaves_a_layer_declared_by_the_view_that_showed_it_raises_the_content_number() {
    let [before, after] = content_numbers_around_a_press(card_that_shows_a_box);
    assert!(after > before, "{before} then {after}");
}

#[test]
fn a_list_s_row_that_leaves_for_one_that_draws_nothing_raises_the_content_number() {
    let [before, after] = content_numbers_around_a_press(list_whose_second_row_is_replaced);
    assert!(after > before, "{before} then {after}");
}

fn list_whose_last_row_leaves(values: &Values) -> View<Press> {
    list_of(values.items)
}

#[test]
fn a_list_s_row_that_leaves_with_none_in_its_place_takes_its_place_out_of_what_the_layer_covers() {
    let mut app = started(list_whose_last_row_leaves, Size::new(100.0, 400.0));
    let before = the_declared_layer(&mut app, 0).expect("a layer is declared");
    press(&mut app, 10);
    let after = the_declared_layer(&mut app, 20).expect("a layer is declared");

    assert_eq!(before.covered, rect(8.0, 0.0, 84.0, 168.0));
    assert_eq!(after.covered, rect(8.0, 0.0, 84.0, 110.0));
    assert!(
        after.content_number > before.content_number,
        "{before:?} then {after:?}"
    );
}

fn tall_card_in_an_animation(values: &Values) -> View<Press> {
    column((animation(
        animated("place", values.goal, 0.1),
        |_| GroupNumbers::NONE,
        column((
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
            column(()).style(sized(100.0, 100.0)).draw(fill_box),
        ))
        .style(sized(100.0, 300.0))
        .draw(fill_box),
    ),))
}

#[test]
fn a_layer_declared_again_has_another_content_number_than_while_it_was_declared_before() {
    let mut app = started(tall_card_in_an_animation, Size::new(100.0, 150.0));
    let at_first = the_declared_layer(&mut app, 0);
    press(&mut app, 10);
    let first_run = the_declared_layer(&mut app, 20).expect("the first run declares a layer");
    let at_rest = the_declared_layer(&mut app, 20_000);
    app.handle_event(at(
        20_010,
        HostEventKind::StateChanged(state(Size::new(100.0, 400.0), 1.0)),
    ));
    let grown_at_rest = the_declared_layer(&mut app, 20_020);
    press(&mut app, 20_030);
    let second_run = the_declared_layer(&mut app, 20_040).expect("the second run declares a layer");

    assert_eq!([at_first, at_rest, grown_at_rest], [None; 3]);
    assert_eq!(
        [first_run.covered, second_run.covered],
        [rect(0.0, 0.0, 100.0, 300.0); 2]
    );
    assert!(
        second_run.content_number > first_run.content_number,
        "{first_run:?} then {second_run:?}"
    );
}
