use drawing::{Colour, DisplayItem};
use geometry::Size;
use host_contract::{App, Frame, HostEventKind};
use interface_kit::{
    FieldEnd, KitApp, KitParts, TextFieldEvents, TextFieldLook, TextFieldShape, View, column,
    text_field_marked,
};
use reactive_values::{Reactive, Readable, set_time_limit_clock};

use crate::support::drawn;
use crate::view_tree::{at, frame_at, never_kept, sized, state, stopped_clock};

const ROW_EDGE: Colour = Colour {
    red: 55,
    green: 52,
    blue: 44,
    alpha: 31,
};
const DESTRUCTIVE: Colour = Colour::opaque(201, 52, 37);

#[derive(Debug)]
struct Model {
    shape: TextFieldShape,
    problem: Option<String>,
}

#[derive(Clone, Copy)]
struct Values {
    shape: Reactive<TextFieldShape>,
    problem: Reactive<Option<String>>,
}

#[derive(Clone, Debug)]
struct Ignored;

fn ignore_edit(_: String) -> Ignored {
    Ignored
}

const fn ignore_end(_: FieldEnd) -> Ignored {
    Ignored
}

fn root(values: &Values) -> View<Ignored> {
    column((text_field_marked(
        "field",
        "Field",
        TextFieldLook {
            shape: values.shape.get(),
            leading: None,
            placeholder: String::new(),
        },
        TextFieldEvents {
            edited: ignore_edit,
            finished: ignore_end,
        },
        values.problem,
    )
    .style(sized(200.0, 28.0)),))
}

fn make_values(model: &Model) -> Values {
    Values {
        shape: Reactive::new("shape", model.shape),
        problem: Reactive::new("problem", model.problem.clone()),
    }
}

fn edges_drawn(frame: &Frame) -> Vec<Colour> {
    drawn(frame)
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::StrokeRoundedRect { colour, .. } => Some(*colour),
            _ => None,
        })
        .collect()
}

fn edges_of_a_field(shape: TextFieldShape, problem: Option<&str>) -> Vec<Colour> {
    set_time_limit_clock(stopped_clock);
    let mut app = KitApp::new(KitParts {
        model: Model {
            shape,
            problem: problem.map(str::to_owned),
        },
        make_values,
        stamp_values: |_: &Model, _: &Values| {},
        root,
        apply: |model, _: Ignored| model,
        other_events: |_, _| None,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(400.0, 300.0), 1.0)),
    ));
    edges_drawn(&app.draw_frame(frame_at(0)))
}

#[test]
fn a_field_in_a_floating_control_s_look_has_no_hairline() {
    assert_eq!(edges_of_a_field(TextFieldShape::Capsule, None), Vec::new());
}

#[test]
fn a_field_with_rounded_corners_keeps_its_hairline() {
    assert_eq!(
        edges_of_a_field(TextFieldShape::Rounded, None),
        vec![ROW_EDGE]
    );
}

#[test]
fn a_field_of_either_shape_with_a_problem_has_its_edge_in_the_destructive_colour() {
    for shape in [TextFieldShape::Capsule, TextFieldShape::Rounded] {
        assert_eq!(
            edges_of_a_field(shape, Some("Taken")),
            vec![DESTRUCTIVE],
            "{shape:?}"
        );
    }
}
