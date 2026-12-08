use host_contract::{App, Haptics, HostEventKind};
use interface_kit::{ControlId, KitApp, Role, View, column};

use crate::view_tree::logged_app::{Logged, Model, Values, focused, started};
use crate::view_tree::{at, sized};

fn text_area() -> View<Logged> {
    column(())
        .named("text area")
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notes")
        .focused_at_start()
}

fn text_area_focused_with_window(_: &Values) -> View<Logged> {
    column((text_area().described_focused_with_window(),)).named("root")
}

fn text_area_focused_alone(_: &Values) -> View<Logged> {
    column((text_area(),)).named("root")
}

fn window_focus(app: &mut KitApp<Model, Values, Logged>, millis: u64, gained: bool) {
    app.handle_event(at(millis, HostEventKind::WindowFocus(gained)));
}

#[test]
fn a_view_described_focused_with_the_window_is_focused_only_while_the_window_has_the_focus() {
    let mut app = started(text_area_focused_with_window, Haptics::NotPlayed);
    let before_window_focus = focused(&app);

    window_focus(&mut app, 10, true);
    let with_window_focus = focused(&app);
    window_focus(&mut app, 20, false);
    let after_window_focus = focused(&app);

    assert_eq!(before_window_focus, []);
    assert_eq!(with_window_focus, [ControlId::new("text area", 0)]);
    assert_eq!(after_window_focus, []);
}

#[test]
fn an_unmarked_view_is_described_focused_without_the_window_focus() {
    let app = started(text_area_focused_alone, Haptics::NotPlayed);

    assert_eq!(focused(&app), [ControlId::new("text area", 0)]);
}
