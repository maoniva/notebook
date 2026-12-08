use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, Group};
use drawing_skia::{CardChoice, RendererPreparation};
use geometry::{Point, Rect, Scale, Scaling, Turn, Vector};

use super::{CLIPPED_FRAME_SIZE, INK, inside_a_rounded_clip, rect};

fn a_circle_moved_inside_a_rounded_clip(clip: Rect) -> DisplayList {
    let mut circle = DisplayList::new();
    circle.push(DisplayItem::FillRoundedRect {
        rect: rect(10.0, 10.0, 26.0, 26.0),
        corner_radius: 13.0,
        colour: INK,
    });
    let mut moved = DisplayList::new();
    moved.push(DisplayItem::Group(
        Group::new(circle).moved(Vector::new(100.0, 80.0)),
    ));
    inside_a_rounded_clip(clip, moved)
}

#[test]
fn a_warm_up_readies_a_draw_moved_by_a_group_inside_a_rounded_clip_where_a_corner_of_the_clip_crosses_it()
 {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .warm_up(
            &a_circle_moved_inside_a_rounded_clip(rect(-40.0, -40.0, 400.0, 320.0)),
            Scale(2.0),
            &surface,
        )
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();

    renderer
        .draw_frame(
            &a_circle_moved_inside_a_rounded_clip(rect(118.0, 88.0, 150.0, 100.0)),
            Scale(2.0),
            &mut surface,
        )
        .unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

fn a_pressed_control_with_its_dots_at_the_end_of_a_row(row_at: Vector) -> DisplayList {
    let mut control = DisplayList::new();
    control.push(DisplayItem::FillRoundedRect {
        rect: rect(5.0, 5.0, 26.0, 26.0),
        corner_radius: 13.0,
        colour: Colour::opaque(241, 240, 237),
    });
    for dot_top in [14.05, 17.05, 20.05] {
        control.push(DisplayItem::FillRoundedRect {
            rect: rect(13.05, dot_top, 1.9, 1.9),
            corner_radius: 0.95,
            colour: INK,
        });
    }
    let mut placed = DisplayList::new();
    placed.push(DisplayItem::Group(
        Group::new(inside_a_rounded_clip(rect(0.0, 0.0, 280.0, 36.0), control)).moved(row_at),
    ));
    placed
}

#[test]
fn a_warm_up_of_a_row_drawn_where_it_stands_readies_the_row_moved_by_a_group() {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .for_warm_up()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .warm_up(
            &a_pressed_control_with_its_dots_at_the_end_of_a_row(Vector::new(0.0, 0.0)),
            Scale(1.0),
            &surface,
        )
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();

    renderer
        .draw_frame(
            &a_pressed_control_with_its_dots_at_the_end_of_a_row(Vector::new(13.0, 190.0)),
            Scale(1.0),
            &mut surface,
        )
        .unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}

fn a_circle_scaled_and_turned_inside_a_rounded_clip(clip: Rect) -> DisplayList {
    let mut circle = DisplayList::new();
    circle.push(DisplayItem::FillRoundedRect {
        rect: rect(10.0, 10.0, 26.0, 26.0),
        corner_radius: 13.0,
        colour: INK,
    });
    let mut scaled_and_turned = DisplayList::new();
    scaled_and_turned.push(DisplayItem::Group(
        Group::new(circle)
            .turned(Turn::new(Point::new(0.0, 0.0), 90.0))
            .scaled(Scaling::new(Point::new(0.0, 0.0), 2.0))
            .moved(Vector::new(200.0, 40.0)),
    ));
    inside_a_rounded_clip(clip, scaled_and_turned)
}

#[test]
fn a_warm_up_readies_a_draw_scaled_and_turned_by_a_group_inside_a_rounded_clip_where_a_corner_of_the_clip_crosses_it()
 {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer
        .warm_up(
            &a_circle_scaled_and_turned_inside_a_rounded_clip(rect(-40.0, -40.0, 400.0, 320.0)),
            Scale(1.0),
            &surface,
        )
        .unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();

    renderer
        .draw_frame(
            &a_circle_scaled_and_turned_inside_a_rounded_clip(rect(154.0, 86.0, 150.0, 100.0)),
            Scale(1.0),
            &mut surface,
        )
        .unwrap();

    assert_eq!(renderer.take_compiled_programs(), Vec::new());
}
