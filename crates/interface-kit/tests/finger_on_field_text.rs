use geometry::{Point, Size};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, InputOffset, InputRange, InputSelection,
    PointerPhase,
};

use crate::support::finger_event_of;
use crate::text_field_views::{FieldsApp, started_on, type_into_focused};
use crate::view_tree::{at, frame_at, state};

const START_OF_PEAR: InputOffset = InputOffset(4);
const END_OF_PEAR: InputOffset = InputOffset(8);

fn started_where_the_platform_runs_selection_gestures() -> FieldsApp {
    let mut host = state(Size::new(400.0, 300.0), 1.0);
    host.abilities.handles_selection_gestures = true;
    started_on(host)
}

fn finger(app: &mut FieldsApp, millis: u64, phase: PointerPhase, x: f32, y: f32) -> EventOutcome {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(finger_event_of(1, phase, x, y)),
    ))
}

fn selection(app: &mut FieldsApp) -> (InputOffset, InputOffset) {
    let selection = app
        .text_input()
        .expect("the first field has the focus")
        .selection();
    (selection.anchor, selection.head)
}

fn with_pear_selected() -> FieldsApp {
    let mut app = started_where_the_platform_runs_selection_gestures();
    finger(&mut app, 10, PointerPhase::Down, 30.0, 14.0);
    finger(&mut app, 20, PointerPhase::Up, 30.0, 14.0);
    type_into_focused(&mut app, "fig pear");
    app.text_input()
        .expect("the first field has the focus")
        .set_selection(InputSelection {
            anchor: START_OF_PEAR,
            head: END_OF_PEAR,
        });
    app.draw_frame(frame_at(30));
    app
}

#[test]
fn a_finger_on_a_fields_text_leaves_the_selection_to_the_platform_that_runs_the_gestures() {
    let mut app = with_pear_selected();

    finger(&mut app, 1000, PointerPhase::Down, 60.0, 14.0);
    let moved = finger(&mut app, 1100, PointerPhase::Move, 20.0, 14.0);
    let after_move = selection(&mut app);
    finger(&mut app, 1200, PointerPhase::Up, 20.0, 14.0);

    assert_eq!(moved, EventOutcome::Ignored);
    assert_eq!(after_move, (START_OF_PEAR, END_OF_PEAR));
    assert_eq!(selection(&mut app), (START_OF_PEAR, END_OF_PEAR));
}

#[test]
fn a_finger_on_a_fields_clear_button_clears_it_where_the_platform_runs_the_gestures() {
    let mut app = with_pear_selected();

    finger(&mut app, 1000, PointerPhase::Down, 106.0, 14.0);
    finger(&mut app, 1100, PointerPhase::Up, 106.0, 14.0);

    assert_eq!(selection(&mut app), (InputOffset(0), InputOffset(0)));
}

#[test]
fn the_ends_of_a_fields_selection_are_the_platforms_handles() {
    let mut app = with_pear_selected();
    let kinds = |app: &FieldsApp| {
        [(4.0, 10.0), (70.0, 20.0), (10.0, 26.0), (106.0, 14.0)]
            .map(|(x, y)| app.hit_kind(Point::new(x, y)))
    };
    assert_eq!(
        kinds(&app),
        [
            HitKind::SelectionHandle,
            HitKind::SelectionHandle,
            HitKind::Text,
            HitKind::Control,
        ]
    );

    app.text_input()
        .expect("the first field has the focus")
        .set_selection(InputSelection {
            anchor: END_OF_PEAR,
            head: END_OF_PEAR,
        });

    assert_eq!(
        kinds(&app),
        [
            HitKind::Control,
            HitKind::Text,
            HitKind::Text,
            HitKind::Control,
        ]
    );
}

#[test]
fn a_selection_wider_than_its_field_is_shown_to_the_platform_as_wide_as_the_fields_room() {
    let mut app = started_where_the_platform_runs_selection_gestures();
    finger(&mut app, 10, PointerPhase::Down, 30.0, 14.0);
    finger(&mut app, 20, PointerPhase::Up, 30.0, 14.0);
    type_into_focused(&mut app, "fig pear plum quince apple cherry");
    app.draw_frame(frame_at(30));
    app.text_input()
        .expect("the first field has the focus")
        .set_selection(InputSelection {
            anchor: InputOffset(0),
            head: InputOffset(33),
        });
    app.draw_frame(frame_at(40));

    let shown = |app: &mut FieldsApp, start: usize, end: usize| {
        app.text_input()
            .expect("the first field has the focus")
            .line_rects(InputRange {
                start: InputOffset(start),
                end: InputOffset(end),
            })
            .iter()
            .map(|line| (line.rect.origin.x, line.rect.size.width))
            .collect::<Vec<_>>()
    };

    assert_eq!(shown(&mut app, 0, 33), [(10.0, 86.0)]);
    assert_eq!(shown(&mut app, 0, 3), [(10.0, 0.0)]);
    assert_eq!(
        app.hit_kind(Point::new(4.0, 10.0)),
        HitKind::SelectionHandle
    );
}
