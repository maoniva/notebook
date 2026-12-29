use drawing::{Colour, DisplayItem, DisplayList, Group, Path, PathStep};
use geometry::{Point, Rect, Size, Turn};
use interface_kit::{FloatingControlDrawing, Picture, PictureStep, Theme};

const CORNER: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(0.0, 0.0),
        PictureStep::LineTo(24.0, 0.0),
        PictureStep::LineTo(24.0, 24.0),
    ],
};

fn group_of_the_picture(turned: f32) -> Group {
    let mut display_list = DisplayList::new();
    FloatingControlDrawing {
        size: Size::new(120.0, 36.0),
        picture: CORNER,
        picture_turned: turned,
        on: false,
        held: false,
    }
    .draw(&Theme::LIGHT, &mut display_list);
    match display_list.items().last() {
        Some(DisplayItem::Group(group)) => group.clone(),
        last => panic!("the picture is drawn last, as a group: {last:?}"),
    }
}

#[test]
fn a_floating_control_turns_its_picture_with_the_same_lines_at_every_turn() {
    let lines = Path::new(vec![
        PathStep::MoveTo(Point::new(10.0, 10.0)),
        PathStep::LineTo(Point::new(26.0, 10.0)),
        PathStep::LineTo(Point::new(26.0, 26.0)),
    ]);
    for turned in [10.0, 45.0] {
        let group = group_of_the_picture(turned);
        assert_eq!(group.turn, Turn::new(Point::new(18.0, 18.0), turned));
        let drawn: Vec<&Path> = group
            .items
            .items()
            .iter()
            .filter_map(|item| match item {
                DisplayItem::StrokePath { path, .. } => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(drawn, [&lines], "turned by {turned}");
    }
}

#[test]
fn a_capsule_draws_its_edge_as_a_stroked_rounded_rectangle() {
    let mut display_list = DisplayList::new();
    FloatingControlDrawing {
        size: Size::new(101.5, 36.0),
        picture: CORNER,
        picture_turned: 0.0,
        on: false,
        held: false,
    }
    .draw_with_hairline(&Theme::LIGHT, &mut display_list);
    let edges: Vec<DisplayItem> = display_list
        .items()
        .iter()
        .filter(|item| matches!(item, DisplayItem::StrokeRoundedRect { .. }))
        .cloned()
        .collect();
    assert_eq!(
        edges,
        [DisplayItem::StrokeRoundedRect {
            rect: Rect::new(Point::new(0.5, 0.5), Size::new(100.5, 35.0)),
            corner_radius: 17.5,
            width: 1.0,
            colour: Colour {
                red: 55,
                green: 52,
                blue: 44,
                alpha: 31,
            },
        }]
    );
}
