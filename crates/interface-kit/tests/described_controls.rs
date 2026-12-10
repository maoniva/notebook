use geometry::{Point, Rect, Size};
use host_contract::{App, Haptics, ScrollerName};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlSizes, ControlState, ControlStates,
    DescribesControls, ListLook, ListRows, Role, View, button, column, leaf, list,
};
use reactive_values::Reactive;

use crate::view_tree::logged_app::{
    BUTTON, DescribingLeaf, Log, Logged, Values, log_view, started,
};
use crate::view_tree::{frame_at, sized};
use crate::views_follower::{ViewsFollower, first_views_seen, forget_views_seen};

#[derive(Clone, Copy)]
struct NoProps;

const LOOK: ListLook = ListLook {
    scroller: ScrollerName("rows"),
    room_above: 0.0,
    room_below: 0.0,
    sizes: ControlSizes::MOUSE,
};

fn row(_: u64, data: Reactive<u64>, _: NoProps) -> View<Logged> {
    column(()).describe(Role::ListRow, data.map(|key| format!("Row {key}")))
}

fn two_rows() -> View<Logged> {
    list(
        "rows",
        Reactive::new("rows", vec![1, 2]),
        ListRows {
            key_of: |key: &u64| *key,
            props: NoProps,
            set_up: row,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
    .named("rows list")
    .describe(Role::List, "Rows")
    .style(sized(100.0, 80.0))
}

fn pressed(name: &'static str) -> View<Logged> {
    button(name)
        .named(name)
        .style(BUTTON)
        .describe(Role::Button, name)
        .on_press(Logged::Pressed(name))
}

fn dialog(_: NoProps) -> View<Logged> {
    column((
        pressed("in dialog"),
        pressed("off in dialog").enabled_from(false),
    ))
}

fn one_control_on_one_off(_: &Log) -> ControlDescriptions {
    let mut descriptions = ControlDescriptions::default();
    for (part, disabled) in [(1, false), (2, true)] {
        descriptions.push(ControlDescription {
            id: ControlId::new("in leaf", part),
            parent: None,
            role: Role::Button,
            label: "In leaf".to_owned(),
            value: None,
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
            states: ControlStates::NONE.with_if(ControlState::Disabled, disabled),
            place_in_set: None,
            problem: None,
        });
    }
    descriptions
}

fn every_kind_of_described_view(values: &Values) -> View<Logged> {
    column((
        leaf("views follower", ViewsFollower).style(sized(10.0, 10.0)),
        leaf(
            "leaf",
            DescribingLeaf {
                log: values.log,
                controls: one_control_on_one_off,
            },
        )
        .style(sized(10.0, 10.0)),
        two_rows(),
        column((
            pressed("off").enabled_from(false),
            column((pressed("hidden"),)).out_of_reach_while(true),
            pressed("first").described_before_siblings(),
        )),
        column(())
            .named("opener")
            .overlay(true, "dialog", NoProps, dialog),
        log_view(values),
    ))
}

fn sorted(controls: impl Iterator<Item = (ControlId, bool)>) -> Vec<(&'static str, u64, bool)> {
    let mut sorted: Vec<_> = controls
        .map(|(id, enabled)| (id.control, id.part, enabled))
        .collect();
    sorted.sort_unstable();
    sorted
}

#[test]
fn the_followers_are_told_the_controls_the_full_descriptions_hold_enabled_where_those_are() {
    let mut app = started(every_kind_of_described_view, Haptics::NotPlayed);
    app.draw_frame(frame_at(16));
    forget_views_seen();
    app.draw_frame(frame_at(32));

    let described = first_views_seen().described;
    let told = sorted(
        described
            .ids()
            .map(|id| (id, described.describes_enabled(id))),
    );
    let in_full = sorted(
        app.control_descriptions()
            .as_slice()
            .iter()
            .map(|control| (control.id, !control.states.contains(ControlState::Disabled))),
    );

    assert_eq!(told, in_full);
    assert_eq!(
        told,
        [
            ("first", 0, true),
            ("in dialog", 0, true),
            ("in leaf", 1, true),
            ("in leaf", 2, false),
            ("log", 0, true),
            ("off", 0, false),
            ("off in dialog", 0, false),
            ("rows", 1, true),
            ("rows", 2, true),
            ("rows list", 0, true),
        ]
    );
}
