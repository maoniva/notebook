use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    ControlId, ControlState, ControlStates, DescribesControls, KitApp, KitParts, Length,
    PlaceInSet, Placing, Role, Style, View, button, column,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};

#[derive(Debug)]
struct Model {
    box_place: Rect,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    box_place: Reactive<Rect>,
}

const fn box_style(place: &Rect) -> Style {
    Style {
        placing: Placing::At(place.origin),
        width: Length::Fixed(place.size.width),
        height: Length::Fixed(place.size.height),
        ..Style::COLUMN
    }
}

fn moved_box(values: &Values) -> View<&'static str> {
    column((
        button("Move")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Move")
            .on_press("move"),
        column(())
            .named("box")
            .describe(Role::Group, "Box")
            .style_from(values.box_place, box_style),
    ))
    .named("root")
}

const fn apply(_: Model, _: &'static str) -> Model {
    Model {
        box_place: Rect::new(Point::new(100.0, 40.0), Size::new(50.0, 10.0)),
    }
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<&'static str> {
    None
}

fn box_rect(app: &KitApp<Model, Values, &'static str>) -> Rect {
    app.control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.label == "Box")
        .expect("the box is described")
        .rect
}

fn started_with(root: fn(&Values) -> View<&'static str>) -> KitApp<Model, Values, &'static str> {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model {
            box_place: Rect::new(Point::new(20.0, 40.0), Size::new(10.0, 10.0)),
        },
        make_values: |model: &Model| Values {
            box_place: Reactive::new("box place", model.box_place),
        },
        stamp_values: |model: &Model, values: &Values| values.box_place.set(model.box_place),
        root,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app
}

#[test]
fn a_view_styled_from_a_value_is_laid_out_again_when_the_value_changes() {
    let mut app = started_with(moved_box);
    let before = box_rect(&app);

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 10.0, 10.0)),
    ));
    app.handle_event(at(
        20,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 10.0, 10.0)),
    ));

    assert_eq!(
        before,
        Rect::new(Point::new(20.0, 40.0), Size::new(10.0, 10.0))
    );
    assert_eq!(
        box_rect(&app),
        Rect::new(Point::new(100.0, 40.0), Size::new(50.0, 10.0))
    );
}

fn expanded_when_moved(place: &Rect) -> ControlStates {
    ControlStates::NONE.with_if(ControlState::Expanded, place.origin.x > 50.0)
}

fn described_inside_a_group(values: &Values) -> View<&'static str> {
    column((
        button("Move")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Move")
            .on_press("move"),
        column((column(())
            .named("box")
            .describe(Role::MenuButton, "Box")
            .describe_states_from(values.box_place, expanded_when_moved)
            .style_from(values.box_place, box_style),))
        .describe_in(ControlId::new("group outside the view tree", 0)),
    ))
    .named("root")
}

#[test]
fn a_view_described_inside_a_named_parent_says_so_with_states_read_from_a_value() {
    let mut app = started_with(described_inside_a_group);
    let box_of = |app: &KitApp<Model, Values, &'static str>| {
        app.control_descriptions()
            .as_slice()
            .iter()
            .find(|description| description.label == "Box")
            .map(|description| (description.parent, description.states))
            .expect("the box is described")
    };
    let before = box_of(&app);

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 10.0, 10.0)),
    ));

    let parent = Some(ControlId::new("group outside the view tree", 0));
    assert_eq!(before, (parent, ControlStates::NONE));
    assert_eq!(
        box_of(&app),
        (parent, ControlStates::NONE.with(ControlState::Expanded))
    );
}

fn place_by_where_it_lies(place: &Rect) -> Option<PlaceInSet> {
    (place.origin.x > 50.0).then_some(PlaceInSet {
        number: 2,
        count: 3,
    })
}

fn box_with_a_place_in_a_set(values: &Values) -> View<&'static str> {
    column((
        button("Move")
            .style(BUTTON_STYLE)
            .describe(Role::Button, "Move")
            .on_press("move"),
        column(())
            .named("box")
            .describe(Role::Group, "Box")
            .describe_place_in_set_from(values.box_place, place_by_where_it_lies)
            .style_from(values.box_place, box_style),
    ))
    .named("root")
}

#[test]
fn a_view_described_with_its_place_in_a_set_reads_it_from_a_value() {
    let mut app = started_with(box_with_a_place_in_a_set);
    let place_of = |app: &KitApp<Model, Values, &'static str>| {
        app.control_descriptions()
            .as_slice()
            .iter()
            .find(|description| description.label == "Box")
            .map(|description| description.place_in_set)
            .expect("the box is described")
    };
    let before = place_of(&app);

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 10.0, 10.0)),
    ));

    assert_eq!(before, None);
    assert_eq!(
        place_of(&app),
        Some(PlaceInSet {
            number: 2,
            count: 3
        })
    );
}

fn box_in_a_clipping_view(values: &Values) -> View<&'static str> {
    column((column((column(())
        .named("box")
        .describe(Role::Group, "Box")
        .style_from(values.box_place, box_style),))
    .named("clipping view")
    .style(box_style(&Rect::new(
        Point::new(0.0, 0.0),
        Size::new(25.0, 100.0),
    )))
    .clips(),))
}

#[test]
fn a_view_that_clips_cuts_what_the_views_inside_it_show_to_its_own_rectangle() {
    let app = started_with(box_in_a_clipping_view);

    assert_eq!(
        box_rect(&app),
        Rect::new(Point::new(20.0, 40.0), Size::new(5.0, 10.0))
    );
}

fn header_drawn_over_a_list(values: &Values) -> View<&'static str> {
    column((
        column(())
            .named("list")
            .describe(Role::List, "List")
            .style(box_style(&Rect::new(
                Point::new(0.0, 0.0),
                Size::new(100.0, 100.0),
            ))),
        column(())
            .named("header")
            .describe(Role::Button, "Header")
            .style_from(values.box_place, box_style)
            .described_before_siblings(),
    ))
    .named("root")
}

#[test]
fn a_view_described_before_its_siblings_is_described_first_though_it_is_drawn_over_them() {
    let app = started_with(header_drawn_over_a_list);

    let labels: Vec<String> = app
        .control_descriptions()
        .as_slice()
        .iter()
        .map(|description| description.label.clone())
        .collect();

    assert_eq!(labels, ["Header", "List"]);
}
