use drawing::{DisplayItem, DisplayList, Group, Path, PathStep};
use geometry::{Point, Size, Turn};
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
    let size = f32::from(Theme::LIGHT.sizes.floating_control.picture_size);
    let (near, far) = (18.0 - size / 2.0, 18.0 + size / 2.0);
    let lines = Path::new(vec![
        PathStep::MoveTo(Point::new(near, near)),
        PathStep::LineTo(Point::new(far, near)),
        PathStep::LineTo(Point::new(far, far)),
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
