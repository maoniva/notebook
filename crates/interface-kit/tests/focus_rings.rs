use drawing::{DisplayItem, DisplayList, PathStep};
use host_contract::{App, Haptics, Key, NamedKey};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, KitApp, Role, Theme, View,
    button, column,
};

use crate::view_tree::logged_app::{
    BUTTON, Log, Logged, Model, Values, log_view, press_control_tab, press_key, started, tab,
};
use crate::view_tree::{frame_at, rect, sized};

fn ring_spans(display_list: &DisplayList, origin_x: f32, found: &mut Vec<(f32, f32)>) {
    for item in display_list.items() {
        match item {
            DisplayItem::StrokePath { path, colour, .. } if *colour == Theme::LIGHT.focus_ring => {
                let xs = path.steps().iter().map(|step| match step {
                    PathStep::MoveTo(to) | PathStep::LineTo(to) | PathStep::CubicTo(_, _, to) => {
                        to.x
                    }
                });
                let (left, right) = xs.fold((f32::MAX, f32::MIN), |(left, right), x| {
                    (left.min(x), right.max(x))
                });
                found.push((origin_x + left, origin_x + right));
            }
            DisplayItem::Group(group) => {
                ring_spans(&group.items, origin_x + group.offset.x, found);
            }
            _ => {}
        }
    }
}

fn drawn_ring_spans(app: &mut KitApp<Model, Values, Logged>, millis: u64) -> Vec<(f32, f32)> {
    let mut found = Vec::new();
    ring_spans(
        &app.draw_frame(frame_at(millis)).display_list,
        0.0,
        &mut found,
    );
    found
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
        column(())
            .named("described")
            .style(sized(120.0, 20.0))
            .describe_from(values.log.map(described_pair)),
        log_view(values),
    ))
}

#[test]
fn the_ring_is_drawn_around_the_control_a_view_describes_from_a_property_not_around_the_view() {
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
fn a_text_area_the_focus_goes_back_to_shows_the_focus_by_its_caret_with_no_ring_around_it() {
    let mut app = started(text_area_and_button, Haptics::NotPlayed);
    app.draw_frame(frame_at(5));
    press_control_tab(&mut app, 10);
    let on_button = drawn_ring_spans(&mut app, 20).len();

    press_key(&mut app, 30, Key::Named(NamedKey::Escape));

    assert_eq!(on_button, 1);
    assert_eq!(drawn_ring_spans(&mut app, 40), vec![]);
}
