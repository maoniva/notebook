use std::cell::RefCell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, Key, KeyEvent, KeyState,
    Modifiers, NamedKey, PointerKind, PointerPhase, ScrollerName, TextInputRequest,
};
use interface_kit::{
    ControlId, DescribesControls, FocusCause, FocusRequest, FocusSeen, KitApp, KitParts, Length,
    ListLook, ListRows, Picture, Placing, Role, RowSwipe, Style, TextFieldEvents, TextFieldLook,
    TextFieldShape, View, ViewsSeen, WrappedControl, button, column, list, text_field, wrapped,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};

thread_local! {
    static TAKEN: RefCell<Vec<(&'static str, PointerPhase)>> = const { RefCell::new(Vec::new()) };
    static PRESSED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static FOCUS_HELD: RefCell<Option<ControlId>> = const { RefCell::new(None) };
    static VIEWS_SEEN: RefCell<Vec<ViewsSeen>> = const { RefCell::new(Vec::new()) };
    static FOCUS_ASKED: RefCell<Option<FocusRequest>> = const { RefCell::new(None) };
}

struct Taker {
    name: &'static str,
    size: Size,
    hit: HitKind,
}

impl WrappedControl for Taker {
    fn handle_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        if self.name == "scrolled ground" && matches!(event.kind, HostEventKind::Scroll(_)) {
            TAKEN.with_borrow_mut(|taken| taken.push((self.name, PointerPhase::Move)));
            return Some(EventOutcome::Handled);
        }
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return None;
        };
        let inside = pointer.position.x < self.size.width && pointer.position.y < self.size.height;
        if !inside {
            return None;
        }
        TAKEN.with_borrow_mut(|taken| taken.push((self.name, pointer.phase)));
        (pointer.phase != PointerPhase::Move || self.name == "panned ground")
            .then_some(EventOutcome::Handled)
    }

    fn draw(&mut self, _: &mut DisplayList) {}

    fn hit_kind(&self, _: Point) -> HitKind {
        self.hit
    }

    fn drain_requests(&mut self, _: &mut Vec<HostRequest>) {}

    fn follow_views(&mut self, views: &ViewsSeen) {
        if self.name == "ground" {
            VIEWS_SEEN.with_borrow_mut(|seen| seen.push(views.clone()));
        }
    }

    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        if self.name == "ground" {
            FOCUS_ASKED.with_borrow_mut(Option::take)
        } else {
            None
        }
    }

    fn keyboard_focus(&self) -> Option<ControlId> {
        if self.name == "ground" {
            FOCUS_HELD.with_borrow(Clone::clone)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Values {
    rows: Reactive<Vec<u64>>,
    marked: Reactive<Option<u64>>,
}

#[derive(Clone, Copy, Debug)]
struct NoProps;

#[derive(Debug)]
struct Model;

const fn placed(x: f32, y: f32, width: f32, height: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        width: Length::Fixed(width),
        height: Length::Fixed(height),
        ..Style::COLUMN
    }
}

fn button_between_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((button("Press")
            .named("the button")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Press")
            .on_press("button"),))
        .style(placed(20.0, 20.0, 100.0, 40.0)),
        wrapped(
            "band",
            Taker {
                name: "band",
                size: Size::new(300.0, 30.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 30.0)),
    ))
    .named("root")
}

fn row_of_list(_: u64, _: Reactive<u64>, _: NoProps) -> View<&'static str> {
    column(()).style(Style {
        height: Length::Fixed(40.0),
        ..Style::COLUMN
    })
}

fn list_over_wrapped(values: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        list(
            "rows",
            values.rows,
            ListRows {
                key_of: |key: &u64| *key,
                props: NoProps,
                set_up: row_of_list,
                on_press: Some(|_| "row"),
                on_menu: None,
            },
            ListLook {
                scroller: ScrollerName("rows"),
                room_above: 0.0,
                room_below: 0.0,
                sizes: interface_kit::ControlSizes::MOUSE,
            },
        )
        .style(placed(0.0, 0.0, 150.0, 200.0))
        .marked_row(values.marked)
        .row_swipe(
            RowSwipe {
                label: "Swipe",
                picture: Picture { steps: &[] },
                action: |_| "swiped",
            },
            true,
        ),
    ))
    .named("root")
}

fn apply(model: Model, action: &'static str) -> Model {
    PRESSED.with_borrow_mut(|pressed| pressed.push(action));
    model
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<&'static str> {
    None
}

fn started() -> KitApp<Model, Values, &'static str> {
    started_with(button_between_wrapped)
}

fn started_with(root: fn(&Values) -> View<&'static str>) -> KitApp<Model, Values, &'static str> {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: Model,
        make_values: |_| Values {
            rows: Reactive::new("rows", vec![1, 2]),
            marked: Reactive::new("marked", None),
        },
        stamp_values: |_, _| {},
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

fn finger(
    app: &mut KitApp<Model, Values, &'static str>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(crate::support::pointer(PointerKind::Finger, phase, x, y)),
    ));
}

fn pointer(
    app: &mut KitApp<Model, Values, &'static str>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) {
    app.handle_event(at(millis, HostEventKind::Pointer(mouse(phase, x, y))));
}

fn key(app: &mut KitApp<Model, Values, &'static str>, millis: u64, named: NamedKey) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(named),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

#[test]
fn a_view_over_a_wrapped_control_takes_the_pointer_before_it_and_a_wrapped_control_over_the_view_before_both()
 {
    let mut app = started();

    pointer(&mut app, 10, PointerPhase::Down, 50.0, 38.0);
    pointer(&mut app, 20, PointerPhase::Up, 50.0, 38.0);
    pointer(&mut app, 30, PointerPhase::Down, 50.0, 25.0);
    pointer(&mut app, 40, PointerPhase::Down, 200.0, 150.0);

    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
    assert_eq!(
        TAKEN.with_borrow(Clone::clone),
        vec![("band", PointerPhase::Down), ("ground", PointerPhase::Down)]
    );
}

#[test]
fn the_kit_s_focus_follows_the_control_a_wrapped_control_holds_it_on() {
    let mut app = started();
    FOCUS_HELD.with_borrow_mut(|held| *held = Some(ControlId::new("the button", 0)));

    key(&mut app, 10, NamedKey::Enter);

    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
}

#[test]
fn a_wrapped_control_is_told_what_the_views_describe_and_where_they_took_the_focus() {
    let mut app = started();
    VIEWS_SEEN.with_borrow_mut(Vec::clear);

    key(&mut app, 10, NamedKey::Tab);

    let seen = VIEWS_SEEN.with_borrow(Clone::clone);
    let told = seen.first().expect("the ground is told after the key");
    assert_eq!(told.focused_by_views, Some(ControlId::new("the button", 0)));
    assert_eq!(
        told.descriptions
            .as_slice()
            .iter()
            .map(|description| description.id)
            .collect::<Vec<_>>(),
        vec![ControlId::new("the button", 0)]
    );
}

#[test]
fn a_finger_on_a_list_s_row_is_shared_with_the_wrapped_control_under_the_list_until_it_leans_into_the_row_s_swipe()
 {
    let mut app = started_with(list_over_wrapped);

    finger(&mut app, 10, PointerPhase::Down, 40.0, 20.0);
    finger(&mut app, 20, PointerPhase::Move, 41.0, 25.0);
    finger(&mut app, 30, PointerPhase::Move, 80.0, 20.0);
    finger(&mut app, 40, PointerPhase::Move, 90.0, 20.0);
    finger(&mut app, 50, PointerPhase::Up, 90.0, 20.0);

    assert_eq!(
        TAKEN.with_borrow(Clone::clone),
        vec![
            ("ground", PointerPhase::Down),
            ("ground", PointerPhase::Move),
            ("ground", PointerPhase::Cancel),
        ]
    );
    assert_eq!(PRESSED.with_borrow(Clone::clone), Vec::<&str>::new());
}

fn draw_hovered(context: &interface_kit::DrawContext, display_list: &mut DisplayList) {
    if context.hovered() {
        display_list.push(drawing::DisplayItem::FillRect {
            rect: geometry::Rect::new(Point::new(0.0, 0.0), context.size()),
            colour: drawing::Colour::opaque(1, 2, 3),
        });
    }
}

fn view_under_a_wrapped_cover(_: &Values) -> View<&'static str> {
    column((
        column(())
            .named("hovered view")
            .style(placed(20.0, 20.0, 100.0, 40.0))
            .hit_kind(HitKind::Control)
            .draw(draw_hovered),
        wrapped(
            "cover",
            Taker {
                name: "cover",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Background,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
    ))
    .named("root")
}

fn holds_hover_fill(items: &DisplayList) -> bool {
    items.items().iter().any(|item| match item {
        drawing::DisplayItem::FillRect { colour, .. } => {
            *colour == drawing::Colour::opaque(1, 2, 3)
        }
        drawing::DisplayItem::Clip { items, .. } => holds_hover_fill(items),
        drawing::DisplayItem::Group(group) => holds_hover_fill(&group.items),
        _ => false,
    })
}

#[test]
fn a_view_under_a_wrapped_control_that_shows_only_background_there_is_hovered() {
    let mut app = started_with(view_under_a_wrapped_cover);

    pointer(&mut app, 10, PointerPhase::Move, 50.0, 38.0);
    let frame = app.draw_frame(frame_at(20));

    assert!(holds_hover_fill(&frame.display_list));
}

fn button_with_a_gap_over_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((
            button("Press")
                .named("the button")
                .style(placed(0.0, 0.0, 100.0, 40.0))
                .describe(Role::Button, "Press")
                .on_press("button"),
            column(())
                .named("gap")
                .style(placed(0.0, 0.0, 30.0, 40.0))
                .hit_kind(HitKind::Background),
        ))
        .style(placed(20.0, 20.0, 100.0, 40.0)),
    ))
    .named("root")
}

#[test]
fn a_view_that_shows_only_background_lets_the_pointer_through_to_the_wrapped_control_under_the_views()
 {
    let mut app = started_with(button_with_a_gap_over_wrapped);

    pointer(&mut app, 10, PointerPhase::Down, 30.0, 38.0);
    pointer(&mut app, 20, PointerPhase::Up, 30.0, 38.0);
    pointer(&mut app, 30, PointerPhase::Down, 80.0, 38.0);
    pointer(&mut app, 40, PointerPhase::Up, 80.0, 38.0);

    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
    assert_eq!(
        TAKEN.with_borrow(Clone::clone),
        vec![("ground", PointerPhase::Down), ("ground", PointerPhase::Up)]
    );
}

fn described_row(key: u64, _: Reactive<u64>, _: NoProps) -> View<&'static str> {
    column(()).describe(Role::ListRow, if key == 1 { "First" } else { "Second" })
}

fn swiped_rows(values: &Values) -> View<&'static str> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |key: &u64| *key,
            props: NoProps,
            set_up: described_row,
            on_press: Some(|_| "row"),
            on_menu: None,
        },
        ListLook {
            scroller: ScrollerName("rows"),
            room_above: 0.0,
            room_below: 0.0,
            sizes: interface_kit::ControlSizes::MOUSE,
        },
    )
    .style(placed(0.0, 0.0, 150.0, 200.0))
    .row_swipe(
        RowSwipe {
            label: "Swipe",
            picture: Picture { steps: &[] },
            action: |_| "swiped",
        },
        true,
    )
}

fn swiped_list_over_panned_ground(values: &Values) -> View<&'static str> {
    column((
        wrapped(
            "panned ground",
            Taker {
                name: "panned ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        swiped_rows(values),
    ))
    .named("root")
}

#[test]
fn a_finger_that_leans_into_a_row_s_swipe_is_taken_from_a_wrapped_control_under_the_list_that_pans_sooner()
 {
    let mut app = started_with(swiped_list_over_panned_ground);

    finger(&mut app, 10, PointerPhase::Down, 40.0, 20.0);
    finger(&mut app, 20, PointerPhase::Move, 50.0, 21.0);
    finger(&mut app, 30, PointerPhase::Move, 80.0, 20.0);

    assert_eq!(
        TAKEN.with_borrow(Clone::clone),
        vec![
            ("panned ground", PointerPhase::Down),
            ("panned ground", PointerPhase::Cancel),
        ]
    );
    let first_row = app
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.label == "First")
        .expect("the first row is described")
        .rect;
    assert_eq!((first_row.origin.x, first_row.size.width), (36.0, 114.0));
}

fn short_list_over_scrolled_ground(values: &Values) -> View<&'static str> {
    column((
        wrapped(
            "scrolled ground",
            Taker {
                name: "scrolled ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        swiped_rows(values).style(placed(0.0, 0.0, 150.0, 60.0)),
    ))
    .named("root")
}

#[test]
fn a_wheel_between_a_list_s_rows_scrolls_the_list_and_not_the_wrapped_control_under_it() {
    let mut app = started_with(short_list_over_scrolled_ground);

    app.handle_event(at(
        10,
        crate::scrolled_views::wheel_lines_at(1.0, 40.0, 55.0),
    ));
    app.draw_frame(frame_at(20));

    assert_eq!(TAKEN.with_borrow(Clone::clone), Vec::new());
    let second_row_top = app
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.label == "Second")
        .expect("the second row is described")
        .rect
        .origin
        .y;
    assert!(second_row_top < 58.0, "{second_row_top}");
}

fn last_focus_seen() -> FocusSeen {
    VIEWS_SEEN
        .with_borrow(|seen| seen.last().map(|views| views.focus))
        .expect("the ground is told of the views")
}

#[test]
fn a_wrapped_control_is_told_the_kit_s_focus_after_a_tab_and_after_a_press_on_a_view() {
    let mut app = started();

    key(&mut app, 10, NamedKey::Tab);
    let after_tab = last_focus_seen();
    pointer(&mut app, 20, PointerPhase::Down, 50.0, 38.0);
    pointer(&mut app, 30, PointerPhase::Up, 50.0, 38.0);
    let after_press = last_focus_seen();

    assert_eq!(
        after_tab,
        FocusSeen {
            focused: ControlId::new("the button", 0),
            shows: true,
        }
    );
    assert_eq!(
        after_press,
        FocusSeen {
            focused: ControlId::new("the button", 0),
            shows: false,
        }
    );
}

fn ask_for_focus(app: &mut KitApp<Model, Values, &'static str>, millis: u64, asked: FocusRequest) {
    FOCUS_ASKED.with_borrow_mut(|request| *request = Some(asked));
    app.handle_event(at(millis, HostEventKind::Wake));
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_view_by_a_key_sends_the_next_key_there_and_shows_the_ring()
 {
    let mut app = started();

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::Key,
        },
    );
    let told = last_focus_seen();
    key(&mut app, 20, NamedKey::Enter);

    assert_eq!(
        told,
        FocusSeen {
            focused: ControlId::new("the button", 0),
            shows: true,
        }
    );
    assert_eq!(PRESSED.with_borrow(Clone::clone), vec!["button"]);
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_view_by_a_press_leaves_the_ring_hidden() {
    let mut app = started();

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("the button", 0),
            cause: FocusCause::Pointer,
        },
    );

    assert_eq!(
        last_focus_seen(),
        FocusSeen {
            focused: ControlId::new("the button", 0),
            shows: false,
        }
    );
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_control_no_view_describes_leaves_it_where_it_was()
{
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::MoveTo {
            control: ControlId::new("nowhere", 0),
            cause: FocusCause::Key,
        },
    );

    assert_eq!(last_focus_seen().focused, ControlId::new("the button", 0));
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_at_start_gives_it_back_there() {
    let mut app = started();
    key(&mut app, 10, NamedKey::Tab);

    ask_for_focus(
        &mut app,
        20,
        FocusRequest::BackToStart {
            cause: FocusCause::Key,
        },
    );

    assert_eq!(last_focus_seen().focused, ControlId::new("root", 0));
}

const fn search_finished(_: interface_kit::FieldEnd) -> &'static str {
    "finished"
}

fn field_over_wrapped(_: &Values) -> View<&'static str> {
    column((
        wrapped(
            "ground",
            Taker {
                name: "ground",
                size: Size::new(300.0, 200.0),
                hit: HitKind::Control,
            },
        )
        .style(placed(0.0, 0.0, 300.0, 200.0)),
        column((text_field(
            "search field",
            "Search",
            TextFieldLook {
                shape: TextFieldShape::Rounded,
                leading: None,
                placeholder: "Search".to_owned(),
            },
            TextFieldEvents {
                edited: |_| "edited",
                finished: search_finished,
            },
        )
        .style(placed(0.0, 0.0, 120.0, 28.0)),))
        .style(placed(20.0, 20.0, 120.0, 28.0)),
    ))
    .named("root")
}

#[test]
fn a_wrapped_control_that_asks_for_the_focus_on_a_text_field_starts_the_host_s_text_input_there() {
    let mut app = started_with(field_over_wrapped);
    app.drain_requests(&mut Vec::new());

    ask_for_focus(
        &mut app,
        10,
        FocusRequest::MoveTo {
            control: ControlId::new("search field", 0),
            cause: FocusCause::App,
        },
    );
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    assert!(
        requests.iter().any(|request| matches!(
            request,
            HostRequest::TextInput(TextInputRequest::Start { .. })
        )),
        "{requests:?}"
    );
    assert_eq!(last_focus_seen().focused, ControlId::new("search field", 0));
}
