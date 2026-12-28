use drawing::Colour;
use geometry::{Insets, Point, Scaling, Size};
use host_contract::{
    App, ClippedPlace, Frame, Haptics, HostEventKind, HostState, PasteControl,
    PlatformPasteControl, PlatformViewSlot, ScrollAxis, ScrollBar, ScrollerName, SheetArea, Sheets,
};
use interface_kit::{
    KitApp, PageBehindSheet, PasteControlLook, PlatformSheet, ScrollViewOptions, Style, View,
    column, scroll_view,
};
use reactive_values::Reactive;

use crate::scrolled_views::wheel_lines_at;
use crate::support::{WHOLE_AREA, click};
use crate::view_tree::logged_app::{
    BUTTON, Logged, Model, Values, described_button, log_view, rounded_field, started,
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

const fn half_about(y: f32) -> Scaling {
    Scaling::new(Point::new(30.0, y), 0.5)
}

fn paste_button(name: &'static str, scaling: Scaling) -> View<Logged> {
    let look = PasteControlLook {
        ink: INK,
        fill: FILL,
        opacity: 255,
        scaling,
        takes_presses: true,
    };
    column((column(())
        .style(rigid(60.0, 30.0))
        .platform_paste_control_over(Reactive::new(name, Some(look))),))
}

const fn paste_control_at(place: ClippedPlace, scaling: Scaling) -> PlatformViewSlot {
    PlatformViewSlot::PasteControl(PlatformPasteControl {
        place,
        ink: INK,
        fill: FILL,
        opacity: 255,
        scaling,
        takes_presses: true,
    })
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
            paste_button("sheet paste", half_about(8192.0 + 75.0)),
            column(()).style(rigid(10.0, 400.0)),
        ))
        .style(Style {
            shrink: 0.0,
            ..Style::COLUMN
        }),
    )
    .style(WHOLE_AREA)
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
    column((
        opener(values),
        paste_button("page paste", half_about(35.0)),
        log_view(values),
    ))
    .named("root")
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

fn slots_in_sheet(frame: &Frame) -> Vec<PlatformViewSlot> {
    frame
        .sheet
        .as_ref()
        .expect("the frame draws the sheet")
        .display_list
        .slots()
}

const SHEET_PASTE_PLACE: ClippedPlace = ClippedPlace {
    rect: rect(0.0, 60.0, 60.0, 30.0),
    clip: rect(0.0, 0.0, 400.0, 200.0),
    clip_corner_radius: 0.0,
};

#[test]
fn a_focused_field_of_the_sheet_has_its_selection_views_slot_in_the_sheet_s_list_alone() {
    let mut app = with_the_sheet_open(page);
    click(&mut app, 30, 5.0, 8192.0 + 45.0);

    let frame = app.draw_frame(frame_at(40));

    let place = rect(0.0, 40.0, 100.0, 20.0);
    assert_eq!(
        slots_in_sheet(&frame),
        [
            PlatformViewSlot::SelectionViews(ClippedPlace {
                rect: place,
                clip: place,
                clip_corner_radius: 0.0,
            }),
            paste_control_at(SHEET_PASTE_PLACE, half_about(75.0)),
        ]
    );
    assert_eq!(frame.display_list.slots(), []);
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
            PlatformViewSlot::SelectionViews(ClippedPlace {
                rect: rect(0.0, -10.0, 100.0, 20.0),
                clip: rect(0.0, 0.0, 100.0, 10.0),
                clip_corner_radius: 0.0,
            }),
            paste_control_at(
                ClippedPlace {
                    rect: rect(0.0, 10.0, 60.0, 30.0),
                    ..SHEET_PASTE_PLACE
                },
                half_about(75.0)
            ),
        ]
    );
}

#[test]
fn a_paste_control_in_the_sheet_and_one_in_the_page_have_a_slot_each_in_their_own_area() {
    let mut app = with_the_sheet_open(page_with_a_paste_control);

    let frame = app.draw_frame(frame_at(30));

    assert_eq!(
        slots_in_sheet(&frame),
        [paste_control_at(SHEET_PASTE_PLACE, half_about(75.0))]
    );
    let on_the_page = rect(0.0, 20.0, 60.0, 30.0);
    assert_eq!(
        frame.display_list.slots(),
        [paste_control_at(
            ClippedPlace {
                rect: on_the_page,
                clip: on_the_page,
                clip_corner_radius: 0.0,
            },
            half_about(35.0)
        )]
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
