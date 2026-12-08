use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    ControlId, DescribesControls, KitApp, KitParts, Length, ListRows, MenuContent, MenuEvents,
    MenuFrom, MenuItem, MenuShown, Placing, Role, Style, View, button, column, menu, views_by_key,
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
    OpenMenu(u64),
    Chose(u32),
    MenuClosed,
    RemoveFirst,
}

#[derive(Debug)]
struct Model {
    items: Vec<Item>,
    menu_of: Option<u64>,
    chosen: Vec<u32>,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    items: Reactive<Vec<Item>>,
    menu_of: Reactive<Option<u64>>,
    chosen: Reactive<Vec<u32>>,
}

fn apply(mut model: Model, action: Action) -> Model {
    match action {
        Action::OpenMenu(key) => model.menu_of = Some(key),
        Action::Chose(item) => model.chosen.push(item),
        Action::MenuClosed => model.menu_of = None,
        Action::RemoveFirst => {
            model.items.remove(0);
        }
    }
    model
}

fn wake_removes_the_first(_: &Model, event: &HostEvent) -> Option<Action> {
    (event.kind == HostEventKind::Wake).then_some(Action::RemoveFirst)
}

const REMOVE: f32 = 20.0;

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

#[derive(Clone, Copy)]
struct ItemProps {
    menu_of: Reactive<Option<u64>>,
}

#[derive(Clone, Copy)]
struct ItemMenuProps {
    item: Reactive<Item>,
}

fn item_menu(props: ItemMenuProps) -> View<Action> {
    let item = props.item;
    let shown = derived("item menu shown", move || {
        item.with(|item| MenuShown {
            content: MenuContent {
                id: ControlId::new("item menu", 0),
                label: item.words.to_owned(),
                items: vec![MenuItem::item(1, "Keep"), MenuItem::item(2, "Throw Away")],
            },
            from: MenuFrom::Point(Point::new(130.0, item.top)),
            by_key: false,
        })
    });
    menu(
        shown,
        MenuEvents {
            chosen: Action::Chose,
            closed: || Action::MenuClosed,
        },
    )
}

fn item_view(key: u64, data: Reactive<Item>, props: ItemProps) -> View<Action> {
    let menu_of = props.menu_of;
    let menu_shown = derived("item menu open", move || menu_of.get() == Some(key));
    column(())
        .style_from(data, placed)
        .describe(Role::Button, data.map(|item| item.words.to_owned()))
        .on_press(Action::OpenMenu(key))
        .overlay(
            menu_shown,
            "item menu",
            ItemMenuProps { item: data },
            item_menu,
        )
}

fn button_and_items(values: &Values) -> View<Action> {
    column(vec![
        button("Remove")
            .named("remove button")
            .style(Style {
                placing: Placing::At(Point::new(REMOVE, 0.0)),
                ..BUTTON_STYLE
            })
            .on_press(Action::RemoveFirst),
        column(()).named("chosen").describe(
            Role::Text,
            values.chosen.map(|chosen| format!("Chose {chosen:?}")),
        ),
        views_by_key(
            "item",
            values.items,
            ListRows {
                key_of: |item: &Item| item.key,
                props: ItemProps {
                    menu_of: values.menu_of,
                },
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
            menu_of: None,
            chosen: Vec::new(),
        },
        make_values: |model: &Model| Values {
            items: Reactive::new("items", model.items.clone()),
            menu_of: Reactive::new("menu of", model.menu_of),
            chosen: Reactive::new("chosen", model.chosen.clone()),
        },
        stamp_values: |model: &Model, values: &Values| {
            values.items.set(model.items.clone());
            values.menu_of.set(model.menu_of);
            values.chosen.set(model.chosen.clone());
        },
        root: button_and_items,
        apply,
        other_events: wake_removes_the_first,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(500.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn click(app: &mut KitApp<Model, Values, Action>, x: f32, y: f32, time: u64) {
    app.handle_event(at(
        time,
        HostEventKind::Pointer(mouse(PointerPhase::Down, x, y)),
    ));
    app.handle_event(at(
        time + 1,
        HostEventKind::Pointer(mouse(PointerPhase::Up, x, y)),
    ));
    app.draw_frame(frame_at(time + 2));
}

fn menus_described(app: &KitApp<Model, Values, Action>) -> Vec<(String, Option<ControlId>)> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.role == Role::Menu)
        .map(|description| (description.label.clone(), description.parent))
        .collect()
}

fn described(app: &KitApp<Model, Values, Action>, role: Role) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .filter(|description| description.role == role)
        .map(|description| description.label.clone())
        .collect()
}

fn menu_rect(app: &KitApp<Model, Values, Action>) -> Rect {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.role == Role::Menu)
        .expect("a menu is described")
        .rect
}

#[test]
fn a_menu_opened_from_a_row_reads_the_row_s_handles_inside_the_row() {
    let mut app = started();
    click(&mut app, 30.0, 105.0, 10);

    assert_eq!(
        menus_described(&app),
        vec![("Second".to_owned(), Some(ControlId::new("item", 2)))]
    );
    assert_eq!(menu_rect(&app).origin.x, 130.0);
}

#[test]
fn a_menu_is_offered_every_event_first_and_sends_its_choice_and_its_closing() {
    let mut app = started();
    click(&mut app, 30.0, 55.0, 10);
    let rect = menu_rect(&app);

    click(&mut app, rect.origin.x + 20.0, rect.origin.y + 50.0, 400);

    assert_eq!(menus_described(&app), Vec::new());
    assert_eq!(described(&app, Role::Text), vec!["Chose [2]".to_owned()]);
}

#[test]
fn a_press_outside_a_menu_closes_it_and_reaches_nothing_under_it() {
    let mut app = started();
    click(&mut app, 30.0, 55.0, 10);

    click(&mut app, REMOVE + 10.0, 10.0, 400);

    assert_eq!(menus_described(&app), Vec::new());
    assert_eq!(
        described(&app, Role::Button),
        vec!["First".to_owned(), "Second".to_owned()]
    );
}

#[test]
fn dropping_the_row_drops_the_menu_opened_from_it_with_no_dead_read() {
    let mut app = started();
    click(&mut app, 30.0, 55.0, 10);
    assert_eq!(
        menus_described(&app),
        vec![("First".to_owned(), Some(ControlId::new("item", 1)))]
    );

    app.handle_event(at(400, HostEventKind::Wake));
    app.draw_frame(frame_at(402));
    app.draw_frame(frame_at(800));

    assert_eq!(menus_described(&app), Vec::new());
    assert_eq!(described(&app, Role::Button), vec!["Second".to_owned()]);
}
