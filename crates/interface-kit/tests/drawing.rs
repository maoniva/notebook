use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::PointerPhase;

use crate::support::{mouse, row_of};

#[derive(Debug, PartialEq)]
enum Drawn {
    Rounded(Rect, f32, Colour),
    Glyphs {
        colour: Colour,
        inside: Option<usize>,
    },
}

const ROW_EDGE: Colour = Colour::opaque(219, 218, 215);
const ROW_FILL: Colour = Colour::opaque(255, 254, 252);
const HOVERED: Colour = Colour::opaque(239, 238, 235);
const ON: Colour = Colour::opaque(223, 222, 219);
const HELD: Colour = Colour::opaque(211, 210, 206);
const FOCUS_RING: Colour = Colour::opaque(135, 133, 127);
const INK: Colour = Colour::opaque(55, 52, 44);
const DISABLED_INK: Colour = Colour::opaque(185, 183, 179);

const fn control(x: f32) -> Rect {
    Rect::new(Point::new(x, 55.0), Size::new(26.0, 26.0))
}

fn drawn(row: &interface_kit::Row) -> Vec<Drawn> {
    let mut display_list = DisplayList::new();
    row.draw(&mut display_list);
    let controls: Vec<Rect> = (0..3).filter_map(|index| row.control_rect(index)).collect();
    display_list
        .items()
        .iter()
        .map(|item| match item {
            DisplayItem::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => Drawn::Rounded(*rect, *corner_radius, *colour),
            DisplayItem::GlyphRun(run) => Drawn::Glyphs {
                colour: run.colour,
                inside: controls.iter().position(|rect| {
                    let x = run.origin.x + run.glyphs[0].place.x;
                    let y = run.origin.y + run.glyphs[0].place.y;
                    (rect.origin.x..rect.origin.x + rect.size.width).contains(&x)
                        && (rect.origin.y..rect.origin.y + rect.size.height).contains(&y)
                }),
            },
            DisplayItem::FillRect { .. } => panic!("a row draws only rounded shapes and glyphs"),
        })
        .collect()
}

#[test]
fn a_row_draws_its_edge_its_fill_and_each_label_over_the_look_of_its_control() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row.set_on(0, true);
    row.handle_pointer(&mouse(PointerPhase::Move, 140.0, 60.0));
    assert_eq!(
        drawn(&row),
        [
            Drawn::Rounded(
                Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0)),
                18.0,
                ROW_EDGE
            ),
            Drawn::Rounded(
                Rect::new(Point::new(101.0, 51.0), Size::new(90.0, 34.0)),
                17.0,
                ROW_FILL
            ),
            Drawn::Rounded(control(105.0), 13.0, ON),
            Drawn::Glyphs {
                colour: INK,
                inside: Some(0)
            },
            Drawn::Rounded(control(133.0), 13.0, HOVERED),
            Drawn::Glyphs {
                colour: INK,
                inside: Some(1)
            },
            Drawn::Glyphs {
                colour: INK,
                inside: Some(2)
            },
        ]
    );
}

#[test]
fn a_held_control_looks_held_even_when_it_is_on() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row.set_on(0, true);
    row.handle_pointer(&mouse(PointerPhase::Down, 110.0, 60.0));
    assert_eq!(drawn(&row)[2], Drawn::Rounded(control(105.0), 13.0, HELD));
}

#[test]
fn a_focused_control_draws_a_ring_inside_its_rectangle() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row.set_focused(Some(1));
    assert_eq!(
        drawn(&row)[3..6],
        [
            Drawn::Rounded(control(133.0), 13.0, FOCUS_RING),
            Drawn::Rounded(
                Rect::new(Point::new(135.0, 57.0), Size::new(22.0, 22.0)),
                11.0,
                ROW_FILL
            ),
            Drawn::Glyphs {
                colour: INK,
                inside: Some(1)
            },
        ]
    );
}

#[test]
fn a_disabled_control_draws_its_label_faded_and_no_hover() {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row.set_enabled(2, false);
    row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 60.0));
    assert_eq!(
        drawn(&row)[4],
        Drawn::Glyphs {
            colour: DISABLED_INK,
            inside: Some(2)
        }
    );
    assert_eq!(drawn(&row).len(), 5);
}
