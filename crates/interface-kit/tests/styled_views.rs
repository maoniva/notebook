use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    DescribesControls, KitApp, KitParts, Length, Placing, Role, Style, View, button, column,
};
use reactive_values::{Reactive, set_time_limit_clock};

use crate::support::mouse;
use crate::view_tree::{BUTTON_STYLE, at, frame_at, never_kept, state, stopped_clock};

#[derive(Debug)]
struct Model {
    box_left: f32,
}

#[derive(Clone, Copy, Debug)]
struct Values {
    box_left: Reactive<f32>,
}

fn box_style(left: &f32) -> Style {
    Style {
        placing: Placing::At(Point::new(*left, 40.0)),
        width: Length::Fixed(*left / 2.0),
        height: Length::Fixed(10.0),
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
            .style_from(values.box_left, box_style),
    ))
    .named("root")
}

fn apply(_: Model, _: &'static str) -> Model {
    Model { box_left: 100.0 }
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

#[test]
fn a_view_styled_from_a_value_is_laid_out_again_when_the_value_changes() {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: Model { box_left: 20.0 },
        make_values: |model: &Model| Values {
            box_left: Reactive::new("box left", model.box_left),
        },
        stamp_values: |model: &Model, values: &Values| values.box_left.set(model.box_left),
        root: moved_box,
        apply,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 200.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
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
