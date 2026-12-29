use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use host_contract::{App, HostEvent, HostEventKind, PointerKind, PointerPhase};
use interface_kit::{BarComing, KitParts, Theme, View, bar_coming, column, shown_when};
use reactive_values::Reactive;

use crate::support::{kit_app_offered_its_thread_s_working_time, mouse};
use crate::view_tree::{at, drawn_fills, frame_at, never_kept, sized, state};

#[derive(Clone, Debug)]
struct Model {
    shown: bool,
}

#[derive(Clone, Copy)]
struct Values {
    shown: Reactive<bool>,
    coming: BarComing,
}

fn stamp_values(model: &Model, values: &Values) {
    let shown = model.shown;
    values.shown.set(shown);
    let motion = Theme::LIGHT.for_pointer(PointerKind::Finger).bar_motion;
    values.coming.show(shown, motion);
}

fn mark_as_far_along_as_the_bar_has_come(coming: BarComing) -> View<()> {
    column(())
        .style(sized(200.0, 30.0))
        .draw_from(coming.come(), |come, _, display_list| {
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(geometry::pixels_from_f64(come * 100.0), 0.0),
                    Size::new(1.0, 1.0),
                ),
                colour: Colour::opaque(10, 20, 30),
            });
        })
}

fn button_and_mark_while_shown(values: &Values) -> View<()> {
    column((
        column(()).style(sized(10.0, 10.0)).on_press(()),
        shown_when(
            values.shown,
            "mark",
            values.coming,
            mark_as_far_along_as_the_bar_has_come,
        ),
    ))
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<()> {
    None
}

#[test]
fn a_bar_no_view_has_read_the_coming_of_starts_gone_when_first_shown() {
    let mut app = kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model { shown: false },
        make_values: |model| Values {
            shown: Reactive::new("shown", model.shown),
            coming: bar_coming("coming"),
        },
        stamp_values,
        root: button_and_mark_while_shown,
        apply: |_, ()| Model { shown: true },
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 100.0), 1.0)),
    ));
    app.draw_frame(frame_at(0));
    app.handle_event(at(
        0,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 5.0, 5.0)),
    ));
    let places: Vec<f32> = [0, 60, 300]
        .into_iter()
        .map(|millis| {
            let (_, mark) = drawn_fills(&app.draw_frame(frame_at(millis)))[0];
            mark.origin.x.round()
        })
        .collect();
    assert_eq!(places, [0.0, 64.0, 100.0]);
}
