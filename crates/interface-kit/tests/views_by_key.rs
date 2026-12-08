use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    DescribesControls, DrawContext, KitApp, KitParts, Length, ListRows, Placing, Role, Style, View,
    button, column, views_by_key,
};
use reactive_values::{Reactive, Readable, derived, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};

#[derive(Clone, Debug, PartialEq)]
struct Item {
    key: u64,
    top: f32,
    words: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Move,
    Add,
    Rename,
    Remove,
}

#[derive(Debug)]
struct Model {
    items: Vec<Item>,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    items: Reactive<Vec<Item>>,
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::Move => {
            for item in &mut model.items {
                item.top += 30.0;
            }
        }
        Action::Add => model.items.push(Item {
            key: 3,
            top: 150.0,
            words: "Third",
        }),
        Action::Rename => model.items[0].words = "First renamed",
        Action::Remove => {
            model.items.remove(0);
        }
    }
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<Action> {
    None
}

const MOVE: f32 = 20.0;
const ADD: f32 = 130.0;
const RENAME: f32 = 240.0;
const REMOVE: f32 = 350.0;

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

const fn placed(item: &Item) -> Style {
    Style {
        placing: Placing::At(Point::new(20.0, item.top)),
        width: Length::Fixed(100.0),
        height: Length::Fixed(20.0),
        ..Style::COLUMN
    }
}

fn draw_words(words: &&'static str, _: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, 0.0),
            Size::new(f32::from(u8::try_from(words.len()).unwrap_or(u8::MAX)), 1.0),
        ),
        colour: Colour::opaque(0, 0, 0),
    });
}

#[derive(Clone, Copy)]
struct ItemProps;

fn item_view(_: u64, data: Reactive<Item>, _: ItemProps) -> View<Action> {
    let words = derived("item words", move || data.with(|item| item.words));
    column(())
        .style_from(data, placed)
        .draw_from(words, draw_words)
        .describe(Role::Text, data.map(|item| item.words.to_owned()))
}

fn buttons_and_items(values: &Values) -> View<Action> {
    let buttons = [
        ("Move", Action::Move, MOVE),
        ("Add", Action::Add, ADD),
        ("Rename", Action::Rename, RENAME),
        ("Remove", Action::Remove, REMOVE),
    ]
    .into_iter()
    .map(|(label, action, left)| {
        button(label)
            .named("button")
            .style(Style {
                placing: Placing::At(Point::new(left, 0.0)),
                ..BUTTON_STYLE
            })
            .on_press(action)
    })
    .collect::<Vec<_>>();
    column(vec![
        column(buttons).named("buttons").style(WHOLE_AREA),
        views_by_key(
            "item",
            values.items,
            ListRows {
                key_of: |item: &Item| item.key,
                props: ItemProps,
                set_up: item_view,
                on_press: None,
                on_menu: None,
            },
        )
        .style(WHOLE_AREA),
    ])
    .named("root")
}

fn started() -> KitApp<Model, Values, Action> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            items: vec![
                Item {
                    key: 1,
                    top: 50.0,
                    words: "First",
                },
                Item {
                    key: 2,
                    top: 100.0,
                    words: "Second",
                },
            ],
        },
        make_values: |model: &Model| Values {
            items: Reactive::new("items", model.items.clone()),
        },
        stamp_values: |model: &Model, values: &Values| values.items.set(model.items.clone()),
        root: buttons_and_items,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(500.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn press(app: &mut KitApp<Model, Values, Action>, button_left: f32, time: u64) {
    let x = button_left + 10.0;
    app.handle_event(at(
        time,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, 10.0)),
    ));
    app.handle_event(at(
        time + 1,
        HostEventKind::Pointer(mouse(PointerPhase::Up, x, 10.0)),
    ));
    app.draw_frame(frame_at(time + 2));
}

fn items_described(app: &KitApp<Model, Values, Action>) -> Vec<(String, Rect)> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.role == Role::Text)
        .map(|description| (description.label.clone(), description.rect))
        .collect()
}

const fn item_rect(top: f32) -> Rect {
    Rect::new(Point::new(20.0, top), Size::new(100.0, 20.0))
}

#[test]
fn a_view_by_key_is_set_up_for_each_item_and_placed_by_its_own_style() {
    let app = started();

    assert_eq!(
        items_described(&app),
        [
            ("First".to_owned(), item_rect(50.0)),
            ("Second".to_owned(), item_rect(100.0))
        ]
    );
}

#[test]
fn views_by_key_moved_by_their_items_draw_nothing_again() {
    let mut app = started();

    press(&mut app, MOVE, 10);

    assert_eq!(app.drawn_again(), ["button".to_owned()]);
    assert_eq!(
        items_described(&app),
        [
            ("First".to_owned(), item_rect(80.0)),
            ("Second".to_owned(), item_rect(130.0))
        ]
    );
}

#[test]
fn an_item_added_sets_up_and_draws_only_its_own_view() {
    let mut app = started();

    press(&mut app, ADD, 10);

    assert_eq!(
        app.drawn_again(),
        ["button".to_owned(), "item row 3".to_owned()]
    );
    assert_eq!(
        items_described(&app),
        [
            ("First".to_owned(), item_rect(50.0)),
            ("Second".to_owned(), item_rect(100.0)),
            ("Third".to_owned(), item_rect(150.0))
        ]
    );
}

#[test]
fn an_item_changed_draws_only_its_own_view_again() {
    let mut app = started();

    press(&mut app, RENAME, 10);

    assert_eq!(
        app.drawn_again(),
        ["button".to_owned(), "item row 1".to_owned()]
    );
    assert_eq!(
        items_described(&app),
        [
            ("First renamed".to_owned(), item_rect(50.0)),
            ("Second".to_owned(), item_rect(100.0))
        ]
    );
}

#[test]
fn an_item_removed_drops_its_view_and_draws_nothing_else_again() {
    let mut app = started();

    press(&mut app, REMOVE, 10);

    assert_eq!(app.drawn_again(), ["button".to_owned()]);
    assert_eq!(
        items_described(&app),
        [("Second".to_owned(), item_rect(100.0))]
    );
}
