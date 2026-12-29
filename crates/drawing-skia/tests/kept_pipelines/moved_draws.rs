use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, Group};
use drawing_skia::{CardChoice, CompiledProgram, RendererPreparation};
use geometry::{Point, Rect, Scale, Scaling, Turn, Vector};

use super::{CLIPPED_FRAME_SIZE, INK, fonts, inside_a_rounded_clip, rect, text};

fn compiled_after_a_warm_up(
    warmed_up: &DisplayList,
    drawn: &DisplayList,
    scale: Scale,
) -> Vec<CompiledProgram> {
    compiled_by_frames_after_a_warm_up(warmed_up, std::slice::from_ref(drawn), scale)
}

fn compiled_by_frames_after_a_warm_up(
    warmed_up: &DisplayList,
    frames: &[DisplayList],
    scale: Scale,
) -> Vec<CompiledProgram> {
    let mut renderer = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .naming_compiled_programs()
        .finish()
        .unwrap();
    let mut surface = renderer.off_screen_surface(CLIPPED_FRAME_SIZE);
    renderer.warm_up(warmed_up, scale, &surface).unwrap();
    let _compiled_by_the_warm_up = renderer.take_compiled_programs();
    for frame in frames {
        renderer.draw_frame(frame, scale, &mut surface).unwrap();
    }
    renderer.take_compiled_programs()
}

fn a_circle_placed_by_a_group_inside_a_rounded_clip(
    clip: Rect,
    placed: impl FnOnce(Group) -> Group,
) -> DisplayList {
    let mut circle = DisplayList::new();
    circle.push(DisplayItem::FillRoundedRect {
        rect: rect(10.0, 10.0, 26.0, 26.0),
        corner_radius: 13.0,
        colour: INK,
    });
    let mut in_a_group = DisplayList::new();
    in_a_group.push(DisplayItem::Group(placed(Group::new(circle))));
    inside_a_rounded_clip(clip, in_a_group)
}

fn a_circle_moved_inside_a_rounded_clip(clip: Rect) -> DisplayList {
    a_circle_placed_by_a_group_inside_a_rounded_clip(clip, |group| {
        group.moved(Vector::new(100.0, 80.0))
    })
}

#[test]
fn a_warm_up_readies_a_draw_moved_by_a_group_inside_a_rounded_clip_where_a_corner_of_the_clip_crosses_it()
 {
    let compiled = compiled_after_a_warm_up(
        &a_circle_moved_inside_a_rounded_clip(rect(-40.0, -40.0, 400.0, 320.0)),
        &a_circle_moved_inside_a_rounded_clip(rect(118.0, 88.0, 150.0, 100.0)),
        Scale(2.0),
    );

    assert_eq!(compiled, Vec::new());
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
    let compiled = compiled_after_a_warm_up(
        &a_pressed_control_with_its_dots_at_the_end_of_a_row(Vector::new(0.0, 0.0)),
        &a_pressed_control_with_its_dots_at_the_end_of_a_row(Vector::new(13.0, 190.0)),
        Scale(1.0),
    );

    assert_eq!(compiled, Vec::new());
}

fn a_circle_scaled_and_turned_inside_a_rounded_clip(clip: Rect) -> DisplayList {
    a_circle_placed_by_a_group_inside_a_rounded_clip(clip, |group| {
        group
            .turned(Turn::new(Point::new(40.0, 0.0), 90.0))
            .scaled(Scaling::new(Point::new(0.0, 40.0), 2.0))
            .moved(Vector::new(120.0, 160.0))
    })
}

#[test]
fn a_warm_up_readies_a_draw_scaled_and_turned_by_a_group_inside_a_rounded_clip_where_a_corner_of_the_clip_crosses_it()
 {
    let compiled = compiled_after_a_warm_up(
        &a_circle_scaled_and_turned_inside_a_rounded_clip(rect(-40.0, -40.0, 400.0, 320.0)),
        &a_circle_scaled_and_turned_inside_a_rounded_clip(rect(154.0, 86.0, 150.0, 100.0)),
        Scale(1.0),
    );

    assert_eq!(compiled, Vec::new());
}

fn a_name_in_a_capsule(left: f32, top: f32, width: f32) -> DisplayList {
    let mut name = DisplayList::new();
    name.push(text(&fonts()[0], left + 16.0, top + 28.0));
    let mut capsule = DisplayList::new();
    capsule.push(DisplayItem::Clip {
        rect: rect(left, top, width, 46.0),
        corner_radius: 23.0,
        items: name,
    });
    capsule
}

#[test]
fn a_warm_up_of_a_name_in_a_capsule_readies_the_name_as_the_capsule_shrinks_and_moves() {
    let frames: Vec<DisplayList> = (0_u8..60)
        .map(|step| {
            let along = f32::from(step);
            a_name_in_a_capsule(
                along.mul_add(0.37, 2.0),
                along.mul_add(0.531, 1.7),
                along.mul_add(-0.71, 100.0),
            )
        })
        .collect();

    let compiled = compiled_by_frames_after_a_warm_up(
        &a_name_in_a_capsule(2.1, 1.7, 99.3),
        &frames,
        Scale(3.0),
    );

    assert_eq!(compiled, Vec::new());
}
