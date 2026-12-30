//! Tests of `drawing` through its public interface.

mod held_items;
mod platform_view_slots;

use drawing::Colour;

#[test]
fn a_see_through_colour_over_an_opaque_one_mixes_by_its_alpha() {
    let paper = Colour::opaque(255, 254, 252);
    let shadow = Colour {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 20,
    };
    let bar_fill = Colour {
        red: 255,
        green: 254,
        blue: 252,
        alpha: 235,
    };

    assert_eq!(shadow.over(paper), Colour::opaque(235, 234, 232));
    assert_eq!(
        bar_fill.over(shadow.over(paper)),
        Colour::opaque(253, 252, 250)
    );
}

#[test]
fn an_opaque_colour_over_another_is_itself_and_a_clear_one_leaves_what_is_under_it() {
    let under = Colour::opaque(18, 18, 18);

    assert_eq!(
        Colour::opaque(28, 27, 24).over(under),
        Colour::opaque(28, 27, 24)
    );
    assert_eq!(
        Colour {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 0
        }
        .over(under),
        under
    );
}

#[test]
fn a_font_gives_the_bytes_of_a_table_it_has_and_none_for_one_it_lacks() {
    let inter: &'static [u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");
    let font = drawing::FontData::new(std::sync::Arc::new(inter), 0);
    let head = font.table(*b"head").unwrap();
    assert_eq!(head.len(), 54);
    assert_eq!(head[18..20], 2048_u16.to_be_bytes());
    assert_eq!(font.table(*b"sbix"), None);
}

fn inter() -> drawing::FontData {
    let inter: &'static [u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");
    drawing::FontData::new(std::sync::Arc::new(inter), 0)
}

fn to_a_tenth(axes: &[drawing::VariationAxisValue]) -> Vec<(&[u8; 4], f32)> {
    axes.iter()
        .map(|axis| (&axis.tag, (axis.value * 10.0).round() / 10.0))
        .collect()
}

#[test]
fn normalized_coordinates_set_each_axis_back_through_the_fonts_avar_and_fvar_tables() {
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[0, 8847])),
        [(b"opsz", 14.0), (b"wght", 700.0)]
    );
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[16384, 4423])),
        [(b"opsz", 32.0), (b"wght", 550.0)]
    );
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[0, -16384])),
        [(b"opsz", 14.0), (b"wght", 100.0)]
    );
}

#[test]
fn an_axis_without_a_coordinate_stays_at_its_default_and_a_font_without_axes_has_none() {
    assert_eq!(
        to_a_tenth(&inter().variation_axis_values(&[])),
        [(b"opsz", 14.0), (b"wght", 400.0)]
    );
    let emoji: &'static [u8] =
        include_bytes!("../../../assets/fonts/test/NotoColorEmoji-Subset.ttf");
    let emoji = drawing::FontData::new(std::sync::Arc::new(emoji), 0);
    assert_eq!(emoji.variation_axis_values(&[0]), []);
}

#[test]
fn an_item_moved_by_a_vector_is_drawn_that_far_away_with_whatever_it_holds() {
    use drawing::{DisplayItem, DisplayList, Group, Path, PathStep};
    use geometry::{Point, Rect, Size, Vector};

    let ink = Colour::opaque(28, 27, 24);
    let fill = |x: f32, y: f32| DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(4.0, 2.0)),
        colour: ink,
    };
    let mut clipped = DisplayList::new();
    clipped.push(fill(1.0, 1.0));
    let mut grouped = DisplayList::new();
    grouped.push(fill(0.0, 0.0));
    let line = |from: Point, to: Point| DisplayItem::StrokePath {
        path: Path::new(vec![PathStep::MoveTo(from), PathStep::LineTo(to)]),
        width: 1.0,
        colour: ink,
    };
    let outline = |x: f32, y: f32| DisplayItem::StrokeRoundedRect {
        rect: Rect::new(Point::new(x, y), Size::new(10.0, 6.0)),
        corner_radius: 3.0,
        width: 1.0,
        colour: ink,
    };
    let filled = |from: Point, to: Point| DisplayItem::FillPath {
        path: Path::new(vec![PathStep::MoveTo(from), PathStep::LineTo(to)]),
        colour: ink,
    };
    let clip = |x: f32, y: f32, items: DisplayList| DisplayItem::Clip {
        rect: Rect::new(Point::new(x, y), Size::new(10.0, 10.0)),
        corner_radius: 2.0,
        items,
    };

    let by = Vector::new(-30.0, 0.5);
    assert_eq!(fill(40.0, 10.0).moved_by(by), fill(10.0, 10.5));
    assert_eq!(outline(30.0, 0.0).moved_by(by), outline(0.0, 0.5));
    assert_eq!(
        line(Point::new(30.0, 0.0), Point::new(32.0, 4.0)).moved_by(by),
        line(Point::new(0.0, 0.5), Point::new(2.0, 4.5))
    );
    assert_eq!(
        filled(Point::new(30.0, 0.0), Point::new(32.0, 4.0)).moved_by(by),
        filled(Point::new(0.0, 0.5), Point::new(2.0, 4.5))
    );
    let mut moved_clipped = DisplayList::new();
    moved_clipped.push(fill(-29.0, 1.5));
    assert_eq!(
        clip(30.0, 0.0, clipped).moved_by(by),
        clip(0.0, 0.5, moved_clipped)
    );
    assert_eq!(
        DisplayItem::Group(Group::new(grouped.clone()).moved(Vector::new(31.0, 1.0))).moved_by(by),
        DisplayItem::Group(Group::new(grouped).moved(Vector::new(1.0, 1.5)))
    );
    let mut two = DisplayList::new();
    two.push(fill(40.0, 10.0));
    two.push(fill(30.0, 0.0));
    let mut two_moved = DisplayList::new();
    two_moved.push(fill(10.0, 10.5));
    two_moved.push(fill(0.0, 0.5));
    assert_eq!(two.moved_by(by), two_moved);
}
mod shared_items;
