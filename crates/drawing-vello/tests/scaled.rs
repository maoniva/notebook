use drawing::{Colour, DisplayItem, DisplayList, RoundedRectShadow};
use drawing_vello::{Image, ProcessorRenderer};
use geometry::{Point, Rect, Scaling, Size};

const BLUE: Colour = Colour::opaque(0, 0, 200);

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn bar(rect: Rect, shadow_drop: f32, shadow_blur_deviation: f32) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect,
        corner_radius: rect.size.height / 2.0,
        drop: shadow_drop,
        blur_deviation: shadow_blur_deviation,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 120,
        },
    }));
    display_list.push(DisplayItem::FillRoundedRect {
        rect,
        corner_radius: rect.size.height / 2.0,
        colour: BLUE,
    });
    display_list
}

fn largest_channel_difference(one: &Image, other: &Image) -> u8 {
    one.premultiplied_rgba()
        .iter()
        .zip(other.premultiplied_rgba())
        .map(|(one, other)| one.abs_diff(*other))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_scaled_group_draws_as_its_items_drawn_at_the_scaled_size_about_the_point() {
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(60.0, 70.0), 0.5),
        items: bar(rect(20.0, 20.0, 80.0, 50.0), 4.0, 6.0),
    });
    let drawn_scaled = ProcessorRenderer::new().draw(&scaled, 120, 100);
    let drawn_small =
        ProcessorRenderer::new().draw(&bar(rect(40.0, 45.0, 40.0, 25.0), 2.0, 3.0), 120, 100);
    assert!(largest_channel_difference(&drawn_scaled, &drawn_small) <= 1);
}

#[test]
fn a_group_scaled_by_one_draws_as_its_items_do() {
    let items = bar(rect(20.0, 20.0, 80.0, 50.0), 4.0, 6.0);
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(60.0, 70.0), 1.0),
        items: items.clone(),
    });
    let drawn_scaled = ProcessorRenderer::new().draw(&scaled, 120, 100);
    let drawn = ProcessorRenderer::new().draw(&items, 120, 100);
    assert_eq!(largest_channel_difference(&drawn_scaled, &drawn), 0);
}
