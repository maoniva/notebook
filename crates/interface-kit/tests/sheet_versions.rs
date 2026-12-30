use geometry::{Insets, Size};
use host_contract::{
    App, HostEventKind, HostRequest, HostState, NamedKey, ScrollerName, SheetArea, Sheets,
};
use interface_kit::{
    ControlId, DescribesControls, KitApp, KitParts, PageBehindSheet, PanelContent, Role,
    SHEET_VERSIONS, Sheet, Style, VersionOnEachPlatform, View, column,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::{able_ios_host, able_linux_host, click, key};
use crate::view_tree::{at, frame_at, never_kept, stopped_clock};

const AREA: Size = Size::new(400.0, 600.0);
const SHEET: Size = Size::new(400.0, 234.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Closed,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    open: Reactive<bool>,
    wanted: Reactive<VersionOnEachPlatform>,
}

type FruitApp = KitApp<(bool, VersionOnEachPlatform), Values, Action>;

fn fruit(_: Values, close: Action) -> PanelContent<Action> {
    PanelContent {
        name: "fruit",
        title: "Fruit",
        scroller: ScrollerName("fruit"),
        line_length: 20.0,
        close,
        body: column(())
            .named("apple")
            .describe(Role::Group, "Apple")
            .style(crate::view_tree::sized(100.0, 40.0)),
    }
}

fn root(values: &Values) -> View<Action> {
    column(())
        .named("root")
        .style(Style::WHOLE_AREA)
        .sheet_wanting(
            values.wanted,
            values.open,
            *values,
            Sheet {
                name: "fruit sheet",
                content: fruit,
                platform_sheet_height: 200.0,
                page_behind: PageBehindSheet::OnlyScrolls,
                close: Action::Closed,
            },
        )
}

const fn with_sheets(mut host: HostState, sheets: Sheets) -> HostState {
    host.area.size = AREA;
    host.abilities.sheets = sheets;
    host
}

fn opened_on(host: HostState, sheets: Sheets, wanted: VersionOnEachPlatform) -> FruitApp {
    set_time_limit_clock(stopped_clock);
    let mut host = with_sheets(host, sheets);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: (true, wanted),
        make_values: |(open, wanted): &(bool, VersionOnEachPlatform)| Values {
            open: Reactive::new("fruit open", *open),
            wanted: Reactive::new("fruit versions", *wanted),
        },
        stamp_values: |(open, _), values: &Values| values.open.set(*open),
        root,
        apply: |(_, wanted), Action::Closed| (false, wanted),
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(0, HostEventKind::Started(host.clone())));
    app.draw_frame(frame_at(0));
    if sheet_requests(&mut app) == [HostRequest::ShowSheet { height: 200.0 }] {
        host.sheet = Some(SheetArea {
            size: SHEET,
            covered: Insets::ZERO,
        });
        app.handle_event(at(1, HostEventKind::StateChanged(host)));
        app.draw_frame(frame_at(2));
    }
    app
}

fn sheet_requests(app: &mut FruitApp) -> Vec<HostRequest> {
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

fn dialog_top(app: &FruitApp) -> Option<f32> {
    (app.control_descriptions().as_slice().iter())
        .find(|control| control.role == Role::Dialog && control.label == "Fruit")
        .map(|dialog| dialog.rect.origin.y)
}

fn labels(app: &FruitApp) -> Vec<String> {
    (app.control_descriptions().as_slice().iter())
        .map(|control| control.label.clone())
        .collect()
}

#[test]
fn the_platform_s_sheet_shows_on_an_iphone_that_has_it() {
    let app = opened_on(able_ios_host(), Sheets::Shown, SHEET_VERSIONS);

    assert_eq!(dialog_top(&app), Some(8192.0));
    assert!(labels(&app).contains(&"Apple".to_owned()));
}

#[test]
fn our_panel_shows_in_the_app_area_where_a_use_wants_it_on_the_iphone() {
    let mut app = opened_on(
        able_ios_host(),
        Sheets::Shown,
        SHEET_VERSIONS.with_ours_on_ios(),
    );

    assert_eq!(dialog_top(&app), Some(46.0));
    assert!(labels(&app).contains(&"Apple".to_owned()));
    key(&mut app, 3, NamedKey::Escape);
    app.draw_frame(frame_at(4));
    app.draw_frame(frame_at(5000));
    assert_eq!(dialog_top(&app), None);
    assert_eq!(sheet_requests(&mut app), []);
}

#[test]
fn our_panel_shows_where_the_host_has_no_sheet_or_the_platform_wants_ours() {
    let without = opened_on(able_ios_host(), Sheets::NotShown, SHEET_VERSIONS);
    let on_linux = opened_on(able_linux_host(), Sheets::Shown, SHEET_VERSIONS);

    assert_eq!(dialog_top(&without), Some(46.0));
    assert_eq!(dialog_top(&on_linux), Some(46.0));
}

#[test]
fn the_version_is_picked_again_when_the_host_comes_to_show_sheets() {
    let mut app = opened_on(able_ios_host(), Sheets::NotShown, SHEET_VERSIONS);
    let host = with_sheets(able_ios_host(), Sheets::Shown);
    app.handle_event(at(5000, HostEventKind::StateChanged(host)));
    app.draw_frame(frame_at(5001));

    assert_eq!(
        sheet_requests(&mut app),
        [HostRequest::ShowSheet { height: 200.0 }]
    );
}

#[test]
fn done_in_the_platform_s_sheet_closes_it() {
    let mut app = opened_on(able_ios_host(), Sheets::Shown, SHEET_VERSIONS);
    let done = app
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|control| control.id == ControlId::new("sheet done", 0))
        .map(|done| (done.label.clone(), done.rect.middle()));
    let (label, middle) = done.expect("the sheet has a button that closes it");
    click(&mut app, 10, middle.x, middle.y);

    assert_eq!(label, "Done");
    assert_eq!(sheet_requests(&mut app), [HostRequest::CloseSheet]);
}
