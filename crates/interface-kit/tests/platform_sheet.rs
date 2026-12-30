use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, Haptics, HitKind, HostEventKind, HostRequest, HostState, NamedKey,
    PointerPhase, ScrollAxis, ScrollBar, ScrollerName, Scrolling, SheetArea, Sheets,
};
use interface_kit::{
    ControlId, DescribesControls, DrawContext, KitApp, OverlayOfViews, PageBehindSheet, Placing,
    PlatformSheet, ScrollViewOptions, Style, View, column, scroll_view,
};

use reactive_values::Reactive;

use crate::support::{NoProps, click, key, mouse_at};
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, described_button, focused, log_view, logged, place_of,
    press_key, slow_to_go, started, started_keeping_the_last_frame_when, tab,
};
use crate::view_tree::{at, frame_at, sized, state};

type LoggedApp = KitApp<Model, Values, Logged>;

const AREA: Size = Size::new(400.0, 300.0);
const PAPER: Colour = Colour::opaque(250, 240, 230);
const IN_SHEET: Colour = Colour::opaque(1, 2, 3);
const OVER_SHEET: Colour = Colour::opaque(4, 5, 6);

fn fill_with(colour: Colour, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour,
    });
}

const fn placed(x: f32, y: f32) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..BUTTON
    }
}

fn over_the_sheet(_: NoProps) -> View<Logged> {
    column((described_button("over", "over", placed(100.0, 0.0))
        .draw(|context, list| fill_with(OVER_SHEET, context, list)),))
    .style(Style::WHOLE_AREA)
}

fn in_the_sheet(values: Values) -> View<Logged> {
    column((
        described_button("first", "first", placed(20.0, 40.0))
            .draw(|context, list| fill_with(IN_SHEET, context, list)),
        described_button("to upper", "open upper", placed(20.0, 80.0)).overlay_of_views(
            values
                .log
                .map(|log| log.pressed_since("open upper", "shut upper")),
            "upper",
            NoProps,
            OverlayOfViews {
                set_up: over_the_sheet,
                close: Logged::Pressed("shut upper"),
            },
        ),
    ))
    .style(Style::WHOLE_AREA)
    .draw(|context, list| fill_with(PAPER, context, list))
}

fn sheet_open(log: &Log) -> bool {
    log.pressed_since("open", "shut")
}

fn opener(
    values: &Values,
    set_up: fn(Values) -> View<Logged>,
    shown: fn(&Log) -> bool,
) -> View<Logged> {
    opener_with_the_page_behind(PageBehindSheet::InReach, values, set_up, shown)
}

fn opener_with_the_page_behind(
    page_behind: PageBehindSheet,
    values: &Values,
    set_up: fn(Values) -> View<Logged>,
    shown: fn(&Log) -> bool,
) -> View<Logged> {
    described_button("opener", "open", BUTTON).platform_sheet(
        values.log.map(shown),
        "sheet",
        *values,
        PlatformSheet {
            set_up,
            height: 200.0,
            page_behind,
            close: Logged::Pressed("shut"),
        },
    )
}

fn page(values: &Values) -> View<Logged> {
    column((
        opener(values, in_the_sheet, sheet_open),
        described_button("other", "other", BUTTON),
        described_button("closer", "shut", BUTTON),
        log_view(values),
    ))
    .named("root")
}

fn phone_state(sheet: Option<Size>) -> HostState {
    let mut phone = state(AREA, 1.0);
    phone.abilities.sheets = Sheets::Shown;
    phone.sheet = sheet.map(|size| SheetArea {
        size,
        covered: Insets::ZERO,
    });
    phone
}

fn report(app: &mut LoggedApp, millis: u64, sheet: Option<Size>) {
    app.handle_event(at(millis, HostEventKind::StateChanged(phone_state(sheet))));
}

fn started_on_a_phone(root: fn(&Values) -> View<Logged>) -> LoggedApp {
    let mut app = started(root, Haptics::NotPlayed);
    report(&mut app, 1, None);
    app.draw_frame(frame_at(2));
    app
}

fn with_the_sheet_open(root: fn(&Values) -> View<Logged>) -> LoggedApp {
    let mut app = started_on_a_phone(root);
    click(&mut app, 10, 5.0, 5.0);
    report(&mut app, 20, Some(Size::new(400.0, 234.0)));
    app.draw_frame(frame_at(21));
    sheet_requests(&mut app);
    app
}

fn sheet_requests(app: &mut LoggedApp) -> Vec<HostRequest> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    requests.retain(|request| {
        matches!(
            request,
            HostRequest::ShowSheet { .. } | HostRequest::CloseSheet
        )
    });
    requests
}

fn fills_of(list: &DisplayList, origin: Point, fills: &mut Vec<(Colour, Rect)>) {
    for item in list.items() {
        match item {
            DisplayItem::FillRect { rect, colour } => fills.push((
                *colour,
                Rect::new(
                    Point::new(origin.x + rect.origin.x, origin.y + rect.origin.y),
                    rect.size,
                ),
            )),
            DisplayItem::Group(group) => fills_of(
                &group.items,
                Point::new(origin.x + group.offset.x, origin.y + group.offset.y),
                fills,
            ),
            _ => {}
        }
    }
}

fn sheet_fills(frame: &Frame) -> Vec<(Colour, Rect)> {
    let mut fills = Vec::new();
    if let Some(sheet) = &frame.sheet {
        fills_of(&sheet.display_list, Point::new(0.0, 0.0), &mut fills);
    }
    fills
}

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn the_kit_asks_for_a_sheet_when_its_value_turns_true_and_closes_it_when_it_turns_false() {
    let mut app = started_on_a_phone(page);
    let asked_before = sheet_requests(&mut app);
    click(&mut app, 10, 5.0, 5.0);
    let asked_open = sheet_requests(&mut app);
    report(&mut app, 20, Some(Size::new(400.0, 200.0)));
    app.draw_frame(frame_at(21));
    let asked_while_open = sheet_requests(&mut app);
    click(&mut app, 30, 5.0, 45.0);

    assert_eq!(asked_before, []);
    assert_eq!(asked_open, [HostRequest::ShowSheet { height: 200.0 }]);
    assert_eq!(asked_while_open, []);
    assert_eq!(sheet_requests(&mut app), [HostRequest::CloseSheet]);
}

#[test]
fn the_sheet_s_views_are_drawn_apart_at_the_size_the_host_gave() {
    let mut app = started_on_a_phone(page);
    click(&mut app, 10, 5.0, 5.0);
    report(&mut app, 20, Some(Size::new(400.0, 234.0)));
    let frame = app.draw_frame(frame_at(21));

    assert_eq!(
        frame.sheet.as_ref().map(|sheet| sheet.size),
        Some(Size::new(400.0, 234.0))
    );
    assert_eq!(
        sheet_fills(&frame),
        [
            (PAPER, rect(0.0, 0.0, 400.0, 234.0)),
            (IN_SHEET, rect(20.0, 40.0, 60.0, 20.0)),
        ]
    );
    let mut behind = Vec::new();
    fills_of(&frame.display_list, Point::new(0.0, 0.0), &mut behind);
    assert_eq!(behind, []);
}

#[test]
fn a_view_in_the_sheet_is_described_and_pressed_where_the_sheet_lies() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 25.0, 8192.0 + 45.0);

    assert_eq!(
        place_of(&app, ControlId::new("first", 0)),
        rect(20.0, 8232.0, 60.0, 20.0)
    );
    assert_eq!(logged(&app), r#"Pressed("open"), Pressed("first")"#);
}

#[test]
fn a_press_on_the_page_behind_reaches_it_and_leaves_the_sheet_open() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 25.0);

    assert_eq!(logged(&app), r#"Pressed("open"), Pressed("other")"#);
    assert_eq!(sheet_requests(&mut app), []);
}

fn page_that_only_scrolls(values: &Values) -> View<Logged> {
    column((
        opener_with_the_page_behind(
            PageBehindSheet::OnlyScrolls,
            values,
            in_the_sheet,
            sheet_open,
        ),
        described_button("other", "other", BUTTON),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_press_on_a_page_that_only_scrolls_reaches_no_view_until_the_sheet_closes() {
    let mut app = with_the_sheet_open(page_that_only_scrolls);
    let outcome = mouse_at(&mut app, 30, PointerPhase::Down, 5.0, 25.0);
    mouse_at(&mut app, 31, PointerPhase::Up, 5.0, 25.0);

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(
        app.hit_kind(Point::new(5.0, 25.0)),
        HitKind::ControlLettingPans
    );
    assert_eq!(logged(&app), r#"Pressed("open")"#);

    click(&mut app, 40, 25.0, 8192.0 + 45.0);
    key(&mut app, 50, NamedKey::Escape);
    report(&mut app, 60, None);
    app.draw_frame(frame_at(61));
    click(&mut app, 70, 5.0, 25.0);
    assert_eq!(
        logged(&app),
        r#"Pressed("open"), Pressed("first"), Pressed("shut"), Pressed("other")"#
    );
}

#[test]
fn a_press_while_the_sheet_is_on_its_way_reaches_no_view_of_a_page_that_only_scrolls() {
    let mut app = started_on_a_phone(page_that_only_scrolls);
    click(&mut app, 10, 5.0, 5.0);
    app.draw_frame(frame_at(11));
    click(&mut app, 12, 5.0, 25.0);

    assert_eq!(logged(&app), r#"Pressed("open")"#);
    assert_eq!(
        app.hit_kind(Point::new(5.0, 25.0)),
        HitKind::ControlLettingPans
    );
}

#[test]
fn a_press_on_the_sheet_s_own_paper_reaches_nothing() {
    let mut app = with_the_sheet_open(page);
    let outcome = mouse_at(&mut app, 30, PointerPhase::Down, 300.0, 8192.0 + 10.0);

    assert_eq!(outcome, EventOutcome::Ignored);
    assert_eq!(logged(&app), r#"Pressed("open")"#);
}

#[test]
fn escape_closes_the_sheet() {
    let mut app = with_the_sheet_open(page);
    key(&mut app, 30, NamedKey::Escape);

    assert_eq!(logged(&app), r#"Pressed("open"), Pressed("shut")"#);
    assert_eq!(sheet_requests(&mut app), [HostRequest::CloseSheet]);
}

#[test]
fn a_sheet_the_person_dismissed_sends_its_closing_action_and_is_not_closed_again() {
    let mut app = with_the_sheet_open(page);
    report(&mut app, 30, None);
    let logged_before = logged(&app);
    app.handle_event(at(30, HostEventKind::SheetDismissed));
    app.draw_frame(frame_at(31));

    assert_eq!(logged_before, r#"Pressed("open")"#);
    assert_eq!(logged(&app), r#"Pressed("open"), Pressed("shut")"#);
    assert_eq!(sheet_requests(&mut app), []);
}

#[test]
fn a_dismissed_sheet_can_be_opened_again() {
    let mut app = with_the_sheet_open(page);
    report(&mut app, 30, None);
    app.handle_event(at(30, HostEventKind::SheetDismissed));
    click(&mut app, 40, 5.0, 5.0);

    assert_eq!(
        sheet_requests(&mut app),
        [HostRequest::ShowSheet { height: 200.0 }]
    );
}

#[test]
fn a_dismissal_told_after_the_app_closed_the_sheet_sends_nothing() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 45.0);
    report(&mut app, 40, None);
    app.handle_event(at(40, HostEventKind::SheetDismissed));

    assert_eq!(logged(&app), r#"Pressed("open"), Pressed("shut")"#);
}

fn slow_sheet(_: Values) -> View<Logged> {
    column((slow_to_go(),)).style(Style::WHOLE_AREA)
}

fn page_with_a_slow_sheet(values: &Values) -> View<Logged> {
    column((
        opener(values, slow_sheet, sheet_open),
        described_button("other", "other", BUTTON),
        described_button("closer", "shut", BUTTON),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_closed_sheet_s_views_go_at_once_so_the_platform_moves_away_the_picture_it_has() {
    let mut app = with_the_sheet_open(page_with_a_slow_sheet);
    click(&mut app, 30, 5.0, 45.0);
    let frame = app.draw_frame(frame_at(40));

    assert_eq!(frame.sheet, None);
}

#[test]
fn a_host_without_sheets_shows_none_and_is_asked_for_none() {
    let mut app = started(page, Haptics::NotPlayed);
    click(&mut app, 10, 5.0, 5.0);
    let frame = app.draw_frame(frame_at(20));

    assert_eq!(logged(&app), r#"Pressed("open")"#);
    assert_eq!(sheet_requests(&mut app), []);
    assert_eq!(frame.sheet, None);
}

#[test]
fn an_overlay_a_view_of_the_sheet_opens_lies_in_the_sheet_too() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 25.0, 8192.0 + 85.0);
    let frame = app.draw_frame(frame_at(40));
    click(&mut app, 50, 105.0, 8192.0 + 5.0);
    let pressed_over = logged(&app);
    click(&mut app, 60, 25.0, 8192.0 + 45.0);

    assert_eq!(
        sheet_fills(&frame).last(),
        Some(&(OVER_SHEET, rect(100.0, 0.0, 60.0, 20.0)))
    );
    assert_eq!(
        pressed_over,
        r#"Pressed("open"), Pressed("open upper"), Pressed("over")"#
    );
    assert_eq!(
        logged(&app),
        r#"Pressed("open"), Pressed("open upper"), Pressed("over"), Pressed("shut upper")"#
    );
}

#[test]
fn a_state_with_the_sheet_as_it_was_draws_its_views_no_differently() {
    let mut app = with_the_sheet_open(page);
    let before = app.draw_frame(frame_at(30));
    click(&mut app, 40, 5.0, 25.0);
    let after = app.draw_frame(frame_at(50));

    assert_eq!(before.sheet, after.sheet);
}

#[test]
fn the_views_of_the_sheet_follow_another_size_the_host_gives() {
    let mut app = with_the_sheet_open(page);
    report(&mut app, 30, Some(Size::new(400.0, 280.0)));
    let frame = app.draw_frame(frame_at(31));

    assert_eq!(
        sheet_fills(&frame).first(),
        Some(&(PAPER, rect(0.0, 0.0, 400.0, 280.0)))
    );
}

#[test]
fn the_focus_goes_round_the_sheet_s_controls_and_back_to_the_opener_once_it_closes() {
    let mut app = with_the_sheet_open(page);
    press_key(&mut app, 30, tab());
    let in_sheet = focused(&app);
    key(&mut app, 40, NamedKey::Escape);
    app.draw_frame(frame_at(41));

    assert_eq!(in_sheet, [ControlId::new("first", 0)]);
    assert_eq!(focused(&app), [ControlId::new("opener", 0)]);
}

fn second_sheet(_: Values) -> View<Logged> {
    column((described_button("second", "second", placed(20.0, 40.0)),)).style(Style::WHOLE_AREA)
}

fn page_with_two_sheets(values: &Values) -> View<Logged> {
    column((
        opener(values, in_the_sheet, sheet_open),
        column((described_button("other", "other", BUTTON).platform_sheet(
            Reactive::new("second shown", true),
            "second sheet",
            *values,
            PlatformSheet {
                set_up: second_sheet,
                height: 200.0,
                page_behind: PageBehindSheet::InReach,
                close: Logged::Pressed("shut second"),
            },
        ),)),
        described_button("closer", "shut", BUTTON),
        log_view(values),
    ))
    .named("root")
}

fn describes(app: &LoggedApp, name: &'static str) -> bool {
    app.control_descriptions()
        .as_slice()
        .iter()
        .any(|description| description.id == ControlId::new(name, 0))
}

#[test]
fn of_two_sheets_whose_values_are_true_the_first_shows_and_the_other_once_it_closes() {
    let mut app = started_on_a_phone(page_with_two_sheets);
    let asked_at_the_start = sheet_requests(&mut app);
    report(&mut app, 5, Some(Size::new(400.0, 200.0)));
    app.draw_frame(frame_at(6));
    let shown_alone = (describes(&app, "first"), describes(&app, "second"));
    click(&mut app, 10, 5.0, 5.0);
    app.draw_frame(frame_at(21));
    let shown_with_the_first = (describes(&app, "first"), describes(&app, "second"));
    click(&mut app, 30, 5.0, 45.0);
    app.draw_frame(frame_at(41));

    assert_eq!(
        asked_at_the_start,
        [HostRequest::ShowSheet { height: 200.0 }]
    );
    assert_eq!(shown_alone, (false, true));
    assert_eq!(shown_with_the_first, (true, false));
    assert_eq!(
        (describes(&app, "first"), describes(&app, "second")),
        (false, true)
    );
}

fn kept_once_the_other_was_pressed(model: &Model) -> bool {
    model.log.holds(&Logged::Pressed("other"))
}

#[test]
fn a_frame_handed_out_again_holds_no_sheet_of_another_size() {
    let mut app = started_keeping_the_last_frame_when(
        page,
        Haptics::NotPlayed,
        kept_once_the_other_was_pressed,
    );
    report(&mut app, 1, None);
    click(&mut app, 10, 5.0, 5.0);
    report(&mut app, 20, Some(Size::new(400.0, 200.0)));
    app.draw_frame(frame_at(21));
    click(&mut app, 30, 5.0, 25.0);
    let same_size = app.draw_frame(frame_at(40));
    report(&mut app, 50, Some(Size::new(400.0, 280.0)));
    let other_size = app.draw_frame(frame_at(51));

    assert_eq!(
        same_size.sheet.map(|sheet| sheet.size),
        Some(Size::new(400.0, 200.0))
    );
    assert_eq!(other_size.sheet, None);
}

fn scrolled_sheet(_: Values) -> View<Logged> {
    column((scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("in sheet"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: 20.0,
        },
        column(()).style(sized(400.0, 900.0)),
    )
    .style(sized(400.0, 200.0)),))
    .style(Style::WHOLE_AREA)
}

fn page_with_a_scrolled_sheet(values: &Values) -> View<Logged> {
    column((opener(values, scrolled_sheet, sheet_open), log_view(values))).named("root")
}

#[test]
fn a_scroll_view_in_the_sheet_has_its_region_there() {
    let mut app = started(page_with_a_scrolled_sheet, Haptics::NotPlayed);
    let on_its_own_scrollers = |sheet| {
        let mut phone = phone_state(sheet);
        phone.abilities.scrolling = Scrolling::HostScroller;
        HostEventKind::StateChanged(phone)
    };
    app.handle_event(at(1, on_its_own_scrollers(None)));
    click(&mut app, 10, 5.0, 5.0);
    app.handle_event(at(20, on_its_own_scrollers(Some(Size::new(400.0, 200.0)))));
    app.draw_frame(frame_at(21));
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);

    let regions: Vec<Rect> = requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::SetScroller(scroller) => Some(scroller.region),
            _ => None,
        })
        .collect();
    assert_eq!(regions.last(), Some(&rect(0.0, 8192.0, 400.0, 200.0)));
}

#[test]
fn a_button_in_the_sheet_answers_the_host_s_question_of_what_lies_there() {
    let app = with_the_sheet_open(page);

    assert_eq!(app.hit_kind(Point::new(25.0, 8237.0)), HitKind::Control);
    assert_eq!(app.hit_kind(Point::new(300.0, 8200.0)), HitKind::Background);
}

fn page_with_the_opener_deeper_in(values: &Values) -> View<Logged> {
    column((
        column((column((opener(values, in_the_sheet, sheet_open),)),)),
        described_button("other", "other", BUTTON),
        described_button("closer", "shut", BUTTON),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_sheet_the_host_gives_frames_after_it_was_asked_for_shows_the_views_of_an_opener_deep_in_the_tree()
 {
    let mut app = started_on_a_phone(page_with_the_opener_deeper_in);
    click(&mut app, 10, 5.0, 5.0);
    app.draw_frame(frame_at(13));
    app.draw_frame(frame_at(14));
    report(&mut app, 20, Some(Size::new(400.0, 200.0)));
    let opened = app.draw_frame(frame_at(21));
    app.draw_frame(frame_at(22));
    report(&mut app, 30, None);
    let gone = app.draw_frame(frame_at(31));

    assert_eq!(
        sheet_fills(&opened).first(),
        Some(&(PAPER, rect(0.0, 0.0, 400.0, 200.0)))
    );
    assert_eq!(gone.sheet, None);
}
