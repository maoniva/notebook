use drawing::Colour;
use geometry::{Insets, Point, Rect, Scaling, Size};
use host_contract::{
    App, ClippedPlace, Frame, Haptics, HostEventKind, HostState, Key, LaidPlatformView, NamedKey,
    PasteControl, PasteControlColours, PlatformView, RoundedClip, ScrollAxis, ScrollBar,
    ScrollerName, SheetArea, Sheets,
};
use interface_kit::{
    KitApp, OverlayOfViews, PageBehindSheet, PasteControlLook, Placing, PlatformSheet,
    ScrollViewOptions, Style, View, column, scroll_view,
};
use reactive_values::Reactive;

use crate::scrolled_views::wheel_lines_at;
use crate::support::{SOME_KEY, click, slots_but_for_their_keys};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, log_view, press_key, rounded_field,
    slow_to_go, started,
};
use crate::view_tree::{at, frame_at, rect, sized, state};

type TestApp = KitApp<Model, Values, Logged>;

const INK: Colour = Colour::opaque(10, 20, 30);
const FILL: Colour = Colour::opaque(240, 241, 242);

const SHEET: SheetArea = SheetArea {
    size: Size::new(400.0, 200.0),
    covered: Insets::ZERO,
};

const fn rigid(width: f32, height: f32) -> Style {
    Style {
        shrink: 0.0,
        ..sized(width, height)
    }
}

fn paste_button(name: &'static str) -> View<Logged> {
    let look = PasteControlLook {
        colours: PasteControlColours {
            ink: INK,
            fill: FILL,
        },
        takes_presses: true,
    };
    column((column(())
        .style(rigid(60.0, 30.0))
        .platform_paste_control_over(Reactive::new(name, Some(look))),))
}

const fn laid(view: PlatformView, place: ClippedPlace) -> LaidPlatformView {
    LaidPlatformView {
        key: SOME_KEY,
        view,
        place,
        opacity: 255,
        scaling: Scaling::NONE,
        takes_presses: true,
    }
}

const fn paste_control_at(place: ClippedPlace) -> LaidPlatformView {
    let colours = PasteControlColours {
        ink: INK,
        fill: FILL,
    };
    laid(PlatformView::PasteControl(colours), place)
}

fn clipped_to_the_sheet(rect: Rect) -> ClippedPlace {
    ClippedPlace {
        rect,
        clips: vec![RoundedClip {
            rect: Rect::new(Point::new(0.0, 0.0), SHEET.size),
            corner_radius: 0.0,
        }],
    }
}

fn sheet(_: Values) -> View<Logged> {
    scroll_view(
        ScrollViewOptions {
            scroller: ScrollerName("in sheet"),
            axis: ScrollAxis::Vertical,
            scroll_bar: ScrollBar::Shown,
            line_length: 20.0,
        },
        column((
            column(()).style(rigid(10.0, 40.0)),
            rounded_field("sheet field", "sheet field").style(rigid(100.0, 20.0)),
            paste_button("sheet paste"),
            column(()).style(rigid(10.0, 400.0)),
        ))
        .style(Style {
            shrink: 0.0,
            ..Style::COLUMN
        }),
    )
    .style(Style::WHOLE_AREA)
}

fn opener(values: &Values) -> View<Logged> {
    described_button("opener", "open", BUTTON).platform_sheet(
        values.log.map(|log| log.pressed_since("open", "shut")),
        "sheet",
        *values,
        PlatformSheet {
            set_up: sheet,
            height: 200.0,
            page_behind: PageBehindSheet::InReach,
            close: Logged::Pressed("shut"),
        },
    )
}

fn page(values: &Values) -> View<Logged> {
    column((opener(values), log_view(values))).named("root")
}

fn page_with_a_paste_control(values: &Values) -> View<Logged> {
    column((opener(values), paste_button("page paste"), log_view(values))).named("root")
}

fn phone_state(sheet: Option<SheetArea>) -> HostState {
    let mut phone = state(Size::new(400.0, 300.0), 1.0);
    phone.abilities.sheets = Sheets::Shown;
    phone.abilities.draws_selection = true;
    phone.abilities.paste_control = PasteControl::Platform;
    phone.sheet = sheet;
    phone
}

fn with_the_sheet_open(root: fn(&Values) -> View<Logged>) -> TestApp {
    let mut app = started(root, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::StateChanged(phone_state(None))));
    app.draw_frame(frame_at(2));
    click(&mut app, 10, 5.0, 5.0);
    app.handle_event(at(
        20,
        HostEventKind::StateChanged(phone_state(Some(SHEET))),
    ));
    app.draw_frame(frame_at(21));
    app
}

fn slots_in_sheet(frame: &Frame) -> Vec<LaidPlatformView> {
    let sheet = (frame.sheet.as_ref()).expect("the frame draws the sheet");
    slots_but_for_their_keys(&sheet.display_list)
}

const SHEET_PASTE_PLACE: Rect = rect(0.0, 60.0, 60.0, 30.0);

#[test]
fn a_focused_field_of_the_sheet_has_its_selection_views_slot_in_the_sheet_s_list_alone() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 8192.0 + 45.0);

    let frame = app.draw_frame(frame_at(40));

    assert_eq!(
        slots_in_sheet(&frame),
        [
            laid(
                PlatformView::SelectionViews,
                clipped_to_the_sheet(rect(0.0, 40.0, 100.0, 20.0))
            ),
            paste_control_at(clipped_to_the_sheet(SHEET_PASTE_PLACE)),
        ]
    );
    assert_eq!(slots_but_for_their_keys(&frame.display_list), []);
}

#[test]
fn the_slots_of_a_scrolled_sheet_follow_its_scroll_clipped_to_what_shows() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 8192.0 + 45.0);
    app.draw_frame(frame_at(31));
    app.handle_event(at(40, wheel_lines_at(2.5, 5.0, 8192.0 + 100.0)));

    let frame = app.draw_frame(frame_at(50));

    assert_eq!(
        slots_in_sheet(&frame),
        [
            laid(
                PlatformView::SelectionViews,
                clipped_to_the_sheet(rect(0.0, -10.0, 100.0, 20.0))
            ),
            paste_control_at(clipped_to_the_sheet(rect(0.0, 10.0, 60.0, 30.0))),
        ]
    );
}

#[test]
fn a_paste_control_in_the_sheet_and_one_in_the_page_have_a_slot_each_in_their_own_area() {
    let mut app = with_the_sheet_open(page_with_a_paste_control);

    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        slots_in_sheet(&frame),
        [paste_control_at(clipped_to_the_sheet(SHEET_PASTE_PLACE))]
    );
    assert_eq!(
        slots_but_for_their_keys(&frame.display_list),
        [paste_control_at(ClippedPlace {
            rect: rect(0.0, 20.0, 60.0, 30.0),
            clips: Vec::new(),
        })]
    );
}

#[test]
fn a_host_that_lays_no_views_of_its_own_is_given_no_slot_in_the_sheet() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 8192.0 + 45.0);
    let mut drawn_by_the_app = phone_state(Some(SHEET));
    drawn_by_the_app.abilities.draws_selection = false;
    drawn_by_the_app.abilities.paste_control = PasteControl::Drawn;
    app.handle_event(at(40, HostEventKind::StateChanged(drawn_by_the_app)));

    let frame = app.draw_frame(frame_at(41));

    assert_eq!(slots_in_sheet(&frame), []);
}

fn overlay_with_a_paste_control(_: Values) -> View<Logged> {
    column((column((paste_button("overlay paste"),)).style(Style {
        placing: Placing::At(Point::new(200.0, 100.0)),
        ..Style::COLUMN
    }),))
    .style(Style::WHOLE_AREA)
}

fn page_that_opens_an_overlay(values: &Values) -> View<Logged> {
    column((
        described_button("opener", "open", BUTTON).overlay_of_views(
            values.log.map(|log| log.pressed_since("open", "shut")),
            "overlay",
            *values,
            OverlayOfViews {
                set_up: overlay_with_a_paste_control,
                close: Logged::Pressed("shut"),
            },
        ),
        paste_button("page paste"),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_paste_control_in_an_overlay_has_a_slot_over_the_page_s_whose_finger_closes_the_overlay() {
    let mut app = started(page_that_opens_an_overlay, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::StateChanged(phone_state(None))));
    app.draw_frame(frame_at(2));
    let on_the_page = Point::new(10.0, 30.0);
    assert!(app.leaves_finger_to_platform_view(on_the_page));

    click(&mut app, 10, 5.0, 5.0);
    let frame = app.draw_frame(frame_at(20));

    let unclipped = |rect| {
        paste_control_at(ClippedPlace {
            rect,
            clips: Vec::new(),
        })
    };
    assert_eq!(
        slots_but_for_their_keys(&frame.display_list),
        [
            unclipped(rect(0.0, 20.0, 60.0, 30.0)),
            unclipped(rect(200.0, 100.0, 60.0, 30.0)),
        ]
    );
    assert!(!app.leaves_finger_to_platform_view(on_the_page));
    assert!(app.leaves_finger_to_platform_view(Point::new(210.0, 110.0)));
}

fn overlay_slow_to_go_with_a_paste_control(values: Values) -> View<Logged> {
    column((overlay_with_a_paste_control(values), slow_to_go())).style(Style::WHOLE_AREA)
}

fn page_that_opens_an_overlay_slow_to_go(values: &Values) -> View<Logged> {
    column((
        described_button("opener", "open", BUTTON).overlay_of_views(
            values.log.map(|log| log.pressed_since("open", "shut")),
            "overlay",
            *values,
            OverlayOfViews {
                set_up: overlay_slow_to_go_with_a_paste_control,
                close: Logged::Pressed("shut"),
            },
        ),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn a_paste_control_in_an_overlay_that_is_going_takes_no_presses() {
    let mut app = started(page_that_opens_an_overlay_slow_to_go, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::StateChanged(phone_state(None))));
    app.draw_frame(frame_at(2));
    click(&mut app, 10, 5.0, 5.0);
    let takes_presses = |frame: Frame| -> Vec<bool> {
        (slots_but_for_their_keys(&frame.display_list).iter())
            .map(|laid| laid.takes_presses)
            .collect()
    };
    let while_open = takes_presses(app.draw_frame(frame_at(20)));

    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let while_going = takes_presses(app.draw_frame(frame_at(40)));

    assert_eq!((while_open, while_going), (vec![true], vec![false]));
}
