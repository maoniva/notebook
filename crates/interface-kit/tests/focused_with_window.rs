use drawing::DisplayList;
use geometry::Size;
use host_contract::{App, Haptics, HostEventKind};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, DrawContext, KitApp, Leaf,
    Role, View, column, leaf,
};

use crate::view_tree::logged_app::{Logged, Model, Values, focused, press_control_tab, started};
use crate::view_tree::{at, rect, sized};

struct TextAreaLeaf;

impl Leaf<Logged> for TextAreaLeaf {
    fn measure(&self) -> Size {
        Size::new(200.0, 100.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        descriptions.push(ControlDescription {
            id: ControlId::new("leaf text area", 0),
            parent: None,
            role: Role::TextArea,
            label: "Leaf notes".to_owned(),
            value: None,
            rect: rect(0.0, 0.0, 200.0, 100.0),
            states: ControlStates::NONE,
            place_in_set: None,
            steps: None,
            problem: None,
        });
    }
}

fn text_area(_: ()) -> View<Logged> {
    column(())
        .named("text area")
        .style(sized(200.0, 100.0))
        .describe(Role::TextArea, "Notes")
        .focused_at_start()
}

fn marked_text_area(_: ()) -> View<Logged> {
    text_area(()).described_focused_with_window()
}

fn text_area_focused_with_window(_: &Values) -> View<Logged> {
    column((marked_text_area(()),)).named("root")
}

fn text_area_focused_alone(_: &Values) -> View<Logged> {
    column((text_area(()),)).named("root")
}

fn marked_around_unmarked_text_area(_: &Values) -> View<Logged> {
    column((column((text_area(()),))
        .named("marked column")
        .described_focused_with_window(),))
    .named("root")
}

fn leaf_focused_with_window(_: &Values) -> View<Logged> {
    column((leaf("leaf text area view", TextAreaLeaf)
        .focused_at_start()
        .described_focused_with_window(),))
    .named("root")
}

fn overlay_focused_with_window(_: &Values) -> View<Logged> {
    column(())
        .named("root")
        .overlay(true, "text area overlay", (), marked_text_area)
}

fn window_focus(app: &mut KitApp<Model, Values, Logged>, millis: u64, gained: bool) {
    app.handle_event(at(millis, HostEventKind::WindowFocus(gained)));
}

fn focused_through_window_focus(app: &mut KitApp<Model, Values, Logged>) -> [Vec<ControlId>; 3] {
    let before_window_focus = focused(app);
    window_focus(app, 100, true);
    let with_window_focus = focused(app);
    window_focus(app, 200, false);
    [before_window_focus, with_window_focus, focused(app)]
}

#[test]
fn a_view_described_focused_with_the_window_is_focused_only_while_the_window_has_the_focus() {
    let mut app = started(text_area_focused_with_window, Haptics::NotPlayed);

    assert_eq!(
        focused_through_window_focus(&mut app),
        [vec![], vec![ControlId::new("text area", 0)], vec![]]
    );
}

#[test]
fn a_leaf_described_focused_with_the_window_is_focused_only_while_the_window_has_the_focus() {
    let mut app = started(leaf_focused_with_window, Haptics::NotPlayed);

    assert_eq!(
        focused_through_window_focus(&mut app),
        [vec![], vec![ControlId::new("leaf text area", 0)], vec![]]
    );
}

#[test]
fn a_view_in_an_overlay_described_focused_with_the_window_is_focused_only_while_the_window_has_the_focus()
 {
    let mut app = started(overlay_focused_with_window, Haptics::NotPlayed);
    press_control_tab(&mut app, 10);

    assert_eq!(
        focused_through_window_focus(&mut app),
        [vec![], vec![ControlId::new("text area", 0)], vec![]]
    );
}

#[test]
fn an_unmarked_view_is_described_focused_whatever_the_window_focus() {
    let mut app = started(text_area_focused_alone, Haptics::NotPlayed);

    assert_eq!(
        focused_through_window_focus(&mut app),
        [
            vec![ControlId::new("text area", 0)],
            vec![ControlId::new("text area", 0)],
            vec![ControlId::new("text area", 0)],
        ]
    );
}

#[test]
fn an_unmarked_view_inside_a_marked_one_is_described_focused_whatever_the_window_focus() {
    let mut app = started(marked_around_unmarked_text_area, Haptics::NotPlayed);

    assert_eq!(
        focused_through_window_focus(&mut app),
        [
            vec![ControlId::new("text area", 0)],
            vec![ControlId::new("text area", 0)],
            vec![ControlId::new("text area", 0)],
        ]
    );
}
