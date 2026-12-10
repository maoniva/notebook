use host_contract::{App, Haptics, Key, NamedKey};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, KitApp, Role, View, button,
    column, leaf,
};

use crate::support::outlines_of_focus_rings;
use crate::view_tree::logged_app::{
    BUTTON, DescribingLeaf, Log, Logged, Model, Values, log_view, press_control_tab, press_key,
    started, tab,
};
use crate::view_tree::{frame_at, rect, sized};

fn drawn_ring_spans(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> Vec<(f32, f32)> {
    outlines_of_focus_rings(&app.draw_frame(frame_at(millis)))
        .iter()
        .map(|outline| (outline.origin.x, outline.origin.x + outline.size.width))
        .collect()
}

fn described_pair(_: &Log) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    for (control, x) in [("first", 0.0), ("second", 60.0)] {
        descriptions.push(ControlDescription {
            id: ControlId::new(control, 0),
            parent: None,
            role: Role::Button,
            label: control.to_owned(),
            value: None,
            rect: rect(x, 0.0, 60.0, 20.0),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
    descriptions
}

fn described_buttons(values: &Values) -> View<Logged> {
    column((
        leaf(
            "described",
            DescribingLeaf {
                log: values.log,
                controls: described_pair,
            },
        )
        .style(sized(120.0, 20.0)),
        log_view(values),
    ))
}

#[test]
fn the_ring_is_drawn_around_the_control_a_leaf_describes_not_around_the_view() {
    let mut app = started(described_buttons, Haptics::NotPlayed);
    press_key(&mut app, 10, tab());
    press_key(&mut app, 20, tab());

    assert_eq!(drawn_ring_spans(&mut app, 30), vec![(59.0, 121.0)]);
}

fn text_area_and_button(values: &Values) -> View<Logged> {
    column((
        column(())
            .named("text area")
            .style(sized(200.0, 100.0))
            .describe(Role::TextArea, "Notes")
            .focused_at_start(),
        button("Press")
            .named("button")
            .style(BUTTON)
            .describe(Role::Button, "Press")
            .on_press(Logged::Pressed("button")),
        log_view(values),
    ))
}

#[test]
fn a_text_area_the_focus_goes_back_to_has_no_ring_around_it() {
    let mut app = started(text_area_and_button, Haptics::NotPlayed);
    app.draw_frame(frame_at(5));
    press_control_tab(&mut app, 10);
    let on_button = drawn_ring_spans(&mut app, 20).len();

    press_key(&mut app, 30, Key::Named(NamedKey::Escape));

    assert_eq!(on_button, 1);
    assert_eq!(drawn_ring_spans(&mut app, 40), vec![]);
}
