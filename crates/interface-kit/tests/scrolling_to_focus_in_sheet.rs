use geometry::{Insets, Rect, Size};
use host_contract::{
    App, Haptics, HostEventKind, HostRequest, HostState, ScrollAxis, ScrollBar, ScrollerName,
    Scrolling, SheetArea, Sheets,
};
use interface_kit::{
    ControlId, KitApp, PlatformSheet, ScrollViewOptions, Style, TextFieldEvents, TextFieldLook,
    TextFieldShape, View, column, scroll_view, text_field,
};

use crate::scrolled_views::wheel_lines_at;
use crate::support::{WHOLE_AREA, click};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, log_view, place_of, started,
};
use crate::view_tree::{at, frame_at, rect, sized, state};

type TestApp = KitApp<Model, Values, Logged>;

const AREA: Size = Size::new(400.0, 300.0);
const IN_SHEET: ScrollerName = ScrollerName("in sheet");

fn field(name: &'static str) -> View<Logged> {
    text_field(
        name,
        name,
        TextFieldLook {
            shape: TextFieldShape::Rounded,
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: |_| Logged::App,
            finished: |_| Logged::App,
        },
    )
    .style(Style {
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

fn page(values: &Values) -> View<Logged> {
    column((
        described_button("opener", "open", BUTTON).platform_sheet(
            values.log.map(|log| log.pressed_since("open", "shut")),
            "sheet",
            *values,
            PlatformSheet {
                set_up: sheet,
                height: 200.0,
                close: Logged::Pressed("shut"),
            },
        ),
        scrolled(ScrollerName("page"), 20.0, "page field", 200.0).style(sized(400.0, 100.0)),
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

fn with_the_sheet_open() -> TestApp {
    let mut app = started(page, Haptics::NotPlayed);
    let mut without_sheet = phone_state(200.0, 0.0);
    without_sheet.sheet = None;
    report(&mut app, 1, without_sheet);
    click(&mut app, 10, 5.0, 5.0);
    report(&mut app, 20, phone_state(200.0, 0.0));
    app
}

fn rect_of(app: &TestApp, name: &'static str) -> Rect {
    place_of(app, ControlId::new(name, 0))
}

fn top_in_sheet(app: &TestApp) -> f32 {
    rect_of(app, "sheet field").origin.y - 8192.0
}

#[test]
fn a_focused_field_of_the_sheet_is_scrolled_above_what_covers_the_sheet_s_foot() {
    let mut app = with_the_sheet_open();
    click(&mut app, 30, 5.0, 8192.0 + 155.0);
    let before = top_in_sheet(&app);
    report(&mut app, 40, phone_state(200.0, 120.0));
    let covered = top_in_sheet(&app);
    report(&mut app, 50, phone_state(160.0, 120.0));

    assert_eq!((before, covered), (150.0, 60.0));
    assert_eq!(top_in_sheet(&app), 20.0);
}

#[test]
fn a_covered_foot_scrolls_no_sheet_whose_field_has_no_focus() {
    let mut app = with_the_sheet_open();
    report(&mut app, 40, phone_state(200.0, 120.0));

    assert_eq!(top_in_sheet(&app), 150.0);
}

#[test]
fn a_sheet_that_changes_scrolls_nothing_of_the_page_to_the_page_s_focused_field() {
    let mut app = with_the_sheet_open();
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
    let mut app = with_the_sheet_open();
    let extents = |app: &mut TestApp| {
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
    let on_its_own_scrollers = |covered_foot| {
        let mut phone = phone_state(200.0, covered_foot);
        phone.abilities.scrolling = Scrolling::HostScroller;
        phone
    };
    report(&mut app, 30, on_its_own_scrollers(0.0));
    let uncovered = extents(&mut app);
    report(&mut app, 40, on_its_own_scrollers(120.0));

    assert_eq!(uncovered, Some(200.0));
    assert_eq!(extents(&mut app), Some(320.0));
}
