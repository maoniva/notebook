use geometry::{Insets, Rect, Size};
use host_contract::{
    App, Haptics, HostEventKind, HostRequest, HostState, ScrollAxis, ScrollBar, ScrollerName,
    Scrolling, SheetArea, Sheets,
};
use interface_kit::{
    ControlId, KitApp, PageBehindSheet, PlatformSheet, ScrollViewOptions, Style, View, column,
    scroll_view,
};

use crate::scrolled_views::wheel_lines_at;
use crate::support::{WHOLE_AREA, click};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, log_view, place_of, press_key, rounded_field,
    started, tab,
};
use crate::view_tree::{at, frame_at, rect, sized, state};

type TestApp = KitApp<Model, Values, Logged>;

const AREA: Size = Size::new(400.0, 300.0);
const IN_SHEET: ScrollerName = ScrollerName("in sheet");

fn field(name: &'static str) -> View<Logged> {
    rounded_field(name, name).style(Style {
        shrink: 0.0,
        ..sized(100.0, 20.0)
    })
}

fn scrolled(
    scroller: ScrollerName,
    room_above_field: f32,
    field_name: &'static str,
    room_below_field: f32,
) -> View<Logged> {
    let room = |height| {
        column(()).style(Style {
            shrink: 0.0,
            ..sized(10.0, height)
        })
    };
    scroll_view(
        ScrollViewOptions {
            scroller,
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: 20.0,
        },
        column((
            room(room_above_field),
            field(field_name),
            room(room_below_field),
        ))
        .style(Style {
            shrink: 0.0,
            ..Style::COLUMN
        }),
    )
}

fn sheet(_: Values) -> View<Logged> {
    scrolled(IN_SHEET, 150.0, "sheet field", 30.0).style(WHOLE_AREA)
}

fn sheet_long_below_its_field(_: Values) -> View<Logged> {
    scrolled(IN_SHEET, 150.0, "sheet field", 6000.0).style(WHOLE_AREA)
}

fn page(values: &Values) -> View<Logged> {
    page_with(values, sheet, 20.0)
}

fn page_with_a_sheet_long_below_its_field(values: &Values) -> View<Logged> {
    page_with(values, sheet_long_below_its_field, 20.0)
}

fn page_with_its_field_far_down(values: &Values) -> View<Logged> {
    page_with(values, sheet, 6000.0)
}

fn page_with(
    values: &Values,
    set_up: fn(Values) -> View<Logged>,
    room_above_page_field: f32,
) -> View<Logged> {
    column((
        described_button("opener", "open", BUTTON).platform_sheet(
            values.log.map(|log| log.pressed_since("open", "shut")),
            "sheet",
            *values,
            PlatformSheet {
                set_up,
                height: 200.0,
                page_behind: PageBehindSheet::InReach,
                close: Logged::Pressed("shut"),
            },
        ),
        scrolled(
            ScrollerName("page"),
            room_above_page_field,
            "page field",
            200.0,
        )
        .style(sized(400.0, 100.0)),
        log_view(values),
    ))
    .named("root")
}

fn phone_state(height: f32, covered_foot: f32) -> HostState {
    let mut phone = state(AREA, 1.0);
    phone.abilities.sheets = Sheets::Shown;
    phone.sheet = Some(SheetArea {
        size: Size::new(400.0, height),
        covered: Insets::new(0.0, 0.0, covered_foot, 0.0),
    });
    phone
}

fn report(app: &mut TestApp, millis: u64, phone: HostState) {
    app.handle_event(at(millis, HostEventKind::StateChanged(phone)));
    app.draw_frame(frame_at(millis + 1));
}

fn phone_without_sheet() -> HostState {
    let mut phone = phone_state(200.0, 0.0);
    phone.sheet = None;
    phone
}

fn with_the_sheet_open(root: fn(&Values) -> View<Logged>) -> TestApp {
    let mut app = started(root, Haptics::NotPlayed);
    report(&mut app, 1, phone_without_sheet());
    click(&mut app, 10, 5.0, 5.0);
    report(&mut app, 20, phone_state(200.0, 0.0));
    app
}

fn rect_of(app: &TestApp, name: &'static str) -> Rect {
    place_of(app, ControlId::new(name, 0))
}

#[test]
fn a_focused_field_of_the_sheet_is_scrolled_above_what_covers_the_sheet_s_foot() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 8192.0 + 155.0);
    let before = rect_of(&app, "sheet field");
    report(&mut app, 40, phone_state(200.0, 120.0));
    let covered = rect_of(&app, "sheet field");
    report(&mut app, 50, phone_state(160.0, 120.0));

    assert_eq!(before, rect(0.0, 8342.0, 100.0, 20.0));
    assert_eq!(covered, rect(0.0, 8252.0, 100.0, 20.0));
    assert_eq!(rect_of(&app, "sheet field"), rect(0.0, 8212.0, 100.0, 20.0));
}

#[test]
fn a_covered_foot_scrolls_no_sheet_whose_field_has_no_focus() {
    let mut app = with_the_sheet_open(page);
    report(&mut app, 40, phone_state(200.0, 120.0));

    assert_eq!(rect_of(&app, "sheet field"), rect(0.0, 8342.0, 100.0, 20.0));
}

#[test]
fn a_sheet_that_changes_scrolls_nothing_of_the_page_to_the_page_s_focused_field() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 45.0);
    app.handle_event(at(35, wheel_lines_at(3.0, 5.0, 60.0)));
    app.draw_frame(frame_at(36));
    let scrolled_away = rect_of(&app, "page field");
    report(&mut app, 40, phone_state(280.0, 120.0));

    assert_eq!(scrolled_away, rect(0.0, 20.0, 100.0, 0.0));
    assert_eq!(rect_of(&app, "page field"), scrolled_away);
}

#[test]
fn a_scroller_that_reaches_under_what_covers_the_sheet_s_foot_can_show_its_end_above_it() {
    let mut app = with_the_sheet_open(page);
    let last_extent = |app: &mut TestApp| {
        let mut requests = Vec::new();
        app.drain_requests(&mut requests);
        (requests.iter())
            .filter_map(|request| match request {
                HostRequest::SetScroller(scroller) if scroller.name == IN_SHEET => {
                    Some(scroller.extent)
                }
                _ => None,
            })
            .next_back()
    };
    let phone_with_host_scrollers = |covered_foot| {
        let mut phone = phone_state(200.0, covered_foot);
        phone.abilities.scrolling = Scrolling::HostScroller;
        phone
    };
    report(&mut app, 30, phone_with_host_scrollers(0.0));
    let uncovered = last_extent(&mut app);
    report(&mut app, 40, phone_with_host_scrollers(120.0));

    assert_eq!(uncovered, Some(200.0));
    assert_eq!(last_extent(&mut app), Some(320.0));
}

#[test]
fn a_page_s_focused_field_scrolled_far_out_of_sight_comes_back_as_the_app_area_s_keyboard_comes() {
    let mut app = started(page_with_its_field_far_down, Haptics::NotPlayed);
    report(&mut app, 1, phone_without_sheet());
    press_key(&mut app, 10, tab());
    press_key(&mut app, 20, tab());
    app.draw_frame(frame_at(21));
    let focused_in_sight = rect_of(&app, "page field");
    app.handle_event(at(30, wheel_lines_at(-400.0, 5.0, 60.0)));
    app.draw_frame(frame_at(31));
    let scrolled_away = rect_of(&app, "page field");
    let mut with_keyboard = phone_without_sheet();
    with_keyboard.area.keyboard = Some(rect(0.0, 200.0, 400.0, 100.0));
    report(&mut app, 40, with_keyboard);

    assert_eq!(focused_in_sight, rect(0.0, 100.0, 100.0, 20.0));
    assert_eq!(scrolled_away, rect(0.0, 120.0, 100.0, 0.0));
    assert_eq!(rect_of(&app, "page field"), rect(0.0, 100.0, 100.0, 20.0));
}

#[test]
fn a_sheet_s_focused_field_scrolled_far_out_of_sight_comes_back_as_the_sheet_changes() {
    let mut app = with_the_sheet_open(page_with_a_sheet_long_below_its_field);
    click(&mut app, 30, 5.0, 8347.0);
    app.handle_event(at(40, wheel_lines_at(400.0, 5.0, 8300.0)));
    app.draw_frame(frame_at(41));
    let scrolled_away = rect_of(&app, "sheet field");
    report(&mut app, 50, phone_state(200.0, 120.0));

    assert_eq!(scrolled_away, rect(0.0, 8192.0, 100.0, 0.0));
    assert_eq!(rect_of(&app, "sheet field"), rect(0.0, 8192.0, 100.0, 20.0));
}
