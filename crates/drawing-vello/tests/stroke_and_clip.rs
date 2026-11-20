use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use drawing_vello::{Image, ProcessorRenderer};
use geometry::{Point, Rect, Size};

const BLUE: Colour = Colour::opaque(0, 0, 200);

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_stroked_path_inks_along_its_line_with_round_ends_and_leaves_the_rest_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(10.0, 20.0)),
            PathStep::LineTo(Point::new(40.0, 20.0)),
        ]),
        width: 4.0,
        colour: BLUE,
    });
    let image = ProcessorRenderer::new(0).draw(&display_list, 60, 40);
    assert_eq!(pixel(&image, 25, 19), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 25, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 9, 19), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 40, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 25, 24), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 5, 20), [0, 0, 0, 0]);
}

#[test]
fn a_clip_draws_its_items_only_inside_its_rounded_rectangle() {
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(60.0, 40.0)),
        colour: BLUE,
    });
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(10.0, 10.0), Size::new(40.0, 20.0)),
        corner_radius: 10.0,
        items: clipped,
    });
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(4.0, 4.0)),
        colour: BLUE,
    });
    let image = ProcessorRenderer::new(0).draw(&display_list, 60, 40);
    assert_eq!(pixel(&image, 30, 20), [0, 0, 200, 255]);
    assert_eq!(pixel(&image, 5, 20), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 10, 10), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 55, 35), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 2, 2), [0, 0, 200, 255]);
}
