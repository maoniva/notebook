use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    App, Haptics, HostEventKind, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey,
};
use interface_kit::{
    ControlId, DrawContext, KitApp, Leaf, OverlayOfViews, Placing, Role, Style, View, button,
    column, leaf,
};

use crate::support::{NoProps, WHOLE_AREA, click, outlines_of_focus_rings};
use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, focused, log_view, logged, press_key, started, tab,
};
use crate::view_tree::{at, frame_at};

const fn open_after_every_other_action(log: &Log) -> bool {
    log.len() % 2 == 1
}

struct NeverStillOnceClosed {
    closed: Cell<bool>,
}

impl Leaf<Logged> for NeverStillOnceClosed {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn close(&self, _: HostTime) {
        self.closed.set(true);
    }

    fn is_still(&self) -> bool {
        !self.closed.get()
    }
}

fn button_inside() -> View<Logged> {
    button("Inside")
        .named("inside")
        .style(Style {
            placing: Placing::At(Point::new(100.0, 100.0)),
            ..BUTTON
        })
        .describe(Role::Button, "Inside")
        .on_press(Logged::Pressed("inside"))
}

fn overlay_with_a_button(_: NoProps) -> View<Logged> {
    column((button_inside(),)).style(WHOLE_AREA)
}

fn overlay_that_goes_slowly(_: NoProps) -> View<Logged> {
    column((
        button_inside(),
        leaf(
            "slow",
            NeverStillOnceClosed {
                closed: Cell::new(false),
            },
        ),
    ))
    .style(WHOLE_AREA)
}

fn opener(values: &Values, set_up: fn(NoProps) -> View<Logged>) -> View<Logged> {
    opening_an_overlay(
        button("Open")
            .named("opener")
            .describe(Role::Button, "Open"),
        values,
        set_up,
    )
}

fn opening_an_overlay(
    view: View<Logged>,
    values: &Values,
    set_up: fn(NoProps) -> View<Logged>,
) -> View<Logged> {
    view.style(BUTTON)
        .on_press(Logged::Pressed("open"))
        .overlay_of_views(
            values.log.map(open_after_every_other_action),
            "overlay",
            NoProps,
            OverlayOfViews {
                set_up,
                close: Logged::Pressed("shut"),
            },
        )
}

fn page_with_another_button(values: &Values) -> View<Logged> {
    column((
        opener(values, overlay_with_a_button),
        button("Other")
            .named("other")
            .style(BUTTON)
            .describe(Role::Button, "Other"),
        log_view(values),
    ))
    .named("root")
}

fn started_with_window_focus(root: fn(&Values) -> View<Logged>) -> KitApp<Model, Values, Logged> {
    let mut app = started(root, Haptics::NotPlayed);
    app.handle_event(at(1, HostEventKind::WindowFocus(true)));
    app
}

#[test]
fn closing_an_overlay_the_focus_never_went_into_leaves_the_focus_where_it_was() {
    let mut app = started_with_window_focus(page_with_another_button);
    press_key(&mut app, 10, tab());
    press_key(&mut app, 11, tab());
    click(&mut app, 20, 10.0, 10.0);
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));

    assert_eq!(logged(&app), "Pressed(\"open\"), Pressed(\"shut\")");
    assert_eq!(focused(&app), vec![ControlId::new("other", 0)]);
}

fn page_whose_overlay_goes_slowly(values: &Values) -> View<Logged> {
    column((opener(values, overlay_that_goes_slowly), log_view(values))).named("root")
}

#[test]
fn an_overlay_that_goes_away_slowly_shows_no_ring_while_its_opener_does() {
    let mut app = started_with_window_focus(page_whose_overlay_goes_slowly);
    click(&mut app, 10, 10.0, 10.0);
    press_key(&mut app, 20, tab());
    let open = outlines_of_focus_rings(&app.draw_frame(frame_at(20)));
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));
    let going = outlines_of_focus_rings(&app.draw_frame(frame_at(30)));

    assert_eq!(
        open,
        vec![Rect::new(Point::new(99.0, 99.0), Size::new(62.0, 22.0))]
    );
    assert_eq!(
        going,
        vec![Rect::new(Point::new(-1.0, -1.0), Size::new(62.0, 22.0))]
    );
}

fn page_whose_opener_is_not_described(values: &Values) -> View<Logged> {
    column((
        opening_an_overlay(column(()), values, overlay_with_a_button),
        log_view(values),
    ))
    .named("root")
}

#[test]
fn an_overlay_with_no_described_view_around_its_opener_gives_the_focus_back_to_the_main_control() {
    let mut app = started_with_window_focus(page_whose_opener_is_not_described);
    click(&mut app, 10, 10.0, 10.0);
    press_key(&mut app, 20, tab());
    let while_open = focused(&app);
    click(&mut app, 30, 200.0, 200.0);
    click(&mut app, 40, 10.0, 10.0);

    assert_eq!(
        logged(&app),
        "Pressed(\"open\"), Pressed(\"shut\"), Pressed(\"open\")"
    );
    assert_eq!(while_open, vec![ControlId::new("inside", 0)]);
    assert_eq!(focused(&app), Vec::new());
}

fn page_whose_opener_lies_in_a_described_group(values: &Values) -> View<Logged> {
    column((column((
        opening_an_overlay(column(()), values, overlay_with_a_button),
        log_view(values),
    ))
    .named("group")
    .describe(Role::Group, "Group"),))
    .named("root")
}

#[test]
fn closing_an_overlay_never_gives_the_focus_to_a_view_tab_does_not_stop_on() {
    let mut app = started_with_window_focus(page_whose_opener_lies_in_a_described_group);
    click(&mut app, 10, 10.0, 10.0);
    press_key(&mut app, 20, tab());
    press_key(&mut app, 30, Key::Named(NamedKey::Escape));

    assert_eq!(logged(&app), "Pressed(\"open\"), Pressed(\"shut\")");
    assert_eq!(focused(&app), Vec::new());
}

fn hold_escape(app: &mut KitApp<Model, Values, Logged>, millis: u64) {
    app.handle_event(at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(NamedKey::Escape),
            state: KeyState::Pressed,
            repeat: true,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

#[test]
fn escape_held_down_closes_one_overlay_and_leaves_the_focus_on_its_opener() {
    let mut app = started_with_window_focus(page_with_another_button);
    click(&mut app, 10, 10.0, 10.0);
    press_key(&mut app, 20, tab());
    hold_escape(&mut app, 30);
    let still_open = focused(&app);
    press_key(&mut app, 40, Key::Named(NamedKey::Escape));
    hold_escape(&mut app, 50);

    assert_eq!(still_open, vec![ControlId::new("inside", 0)]);
    assert_eq!(logged(&app), "Pressed(\"open\"), Pressed(\"shut\")");
    assert_eq!(focused(&app), vec![ControlId::new("opener", 0)]);
}

#[derive(Clone, Copy, Debug)]
struct Shut;

fn empty_overlay(_: NoProps) -> View<Shut> {
    column(()).style(WHOLE_AREA)
}

fn page_with_a_mapped_overlay(values: &Values) -> View<Logged> {
    let mapped = column(())
        .overlay_of_views(
            values.log.map(Log::is_empty),
            "overlay",
            NoProps,
            OverlayOfViews {
                set_up: empty_overlay,
                close: Shut,
            },
        )
        .map_actions(|Shut| Logged::Pressed("shut"));
    column((mapped, log_view(values))).named("root")
}

#[test]
fn the_action_that_closes_an_overlay_is_mapped_at_a_component_s_boundary() {
    let mut app = started_with_window_focus(page_with_a_mapped_overlay);
    press_key(&mut app, 10, Key::Named(NamedKey::Escape));

    assert_eq!(logged(&app), "Pressed(\"shut\")");
}
