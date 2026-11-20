use drawing::{Colour, DisplayItem, DisplayList, PathStep};
use geometry::{Point, Rect, Size};
use host_contract::PointerPhase;
use interface_kit::{Button, Picture, PictureStep, Row, RowItem, Theme};
use text_layout::Fonts;

use crate::support::{mouse, row_of};

#[derive(Debug, PartialEq)]
enum Drawn {
    Rounded(Rect, f32, Colour),
    Line(Rect, Colour),
    Stroke(Vec<PathStep>, f32, Colour),
    Glyphs {
        colour: Colour,
        inside: Option<usize>,
    },
    Clip(Rect, f32, Vec<Self>),
}

const fn ink(alpha: u8) -> Colour {
    Colour {
        red: 55,
        green: 52,
        blue: 44,
        alpha,
    }
}

const SHADOW: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 8,
};
const ROW_FILL: Colour = Colour {
    red: 255,
    green: 254,
    blue: 252,
    alpha: 235,
};
const ROW_EDGE: Colour = ink(31);
const HOVERED: Colour = ink(18);
const ON: Colour = ink(33);
const HELD: Colour = ink(41);
const FOCUS_RING: Colour = Colour::opaque(135, 133, 127);
const INK: Colour = ink(255);
const DISABLED_INK: Colour = Colour::opaque(185, 183, 179);

const fn control(x: f32) -> Rect {
    Rect::new(Point::new(x, 55.0), Size::new(26.0, 26.0))
}

fn drawn_items(items: &[DisplayItem], controls: &[Rect]) -> Vec<Drawn> {
    items
        .iter()
        .map(|item| match item {
            DisplayItem::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => Drawn::Rounded(*rect, *corner_radius, *colour),
            DisplayItem::FillRect { rect, colour } => Drawn::Line(*rect, *colour),
            DisplayItem::StrokePath {
                path,
                width,
                colour,
            } => Drawn::Stroke(path.steps().to_vec(), *width, *colour),
            DisplayItem::GlyphRun(run) => Drawn::Glyphs {
                colour: run.colour,
                inside: controls.iter().position(|rect| {
                    let x = run.origin.x + run.glyphs[0].place.x;
                    let y = run.origin.y + run.glyphs[0].place.y;
                    (rect.origin.x..rect.origin.x + rect.size.width).contains(&x)
                        && (rect.origin.y..rect.origin.y + rect.size.height).contains(&y)
                }),
            },
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => Drawn::Clip(*rect, *corner_radius, drawn_items(items.items(), controls)),
        })
        .collect()
}

fn drawn(row: &Row) -> Vec<Drawn> {
    let mut display_list = DisplayList::new();
    row.draw(&mut display_list);
    let controls: Vec<Rect> = (0..8).filter_map(|index| row.control_rect(index)).collect();
    drawn_items(display_list.items(), &controls)
}

fn inside_the_bar(row: &Row) -> Vec<Drawn> {
    match drawn(row).pop() {
        Some(Drawn::Clip(_, _, inside)) => inside,
        other => panic!("expected the bar's clip last, not {other:?}"),
    }
}

fn placed_row() -> Row {
    let mut row = row_of(&["B", "I", "U"]);
    row.place_at(Point::new(100.0, 50.0));
    row
}

#[test]
fn a_row_draws_its_shadow_edge_and_glass_then_its_controls_clipped_to_the_bar() {
    let mut row = placed_row();
    row.set_on(0, true);
    row.handle_pointer(&mouse(PointerPhase::Move, 140.0, 60.0));
    assert_eq!(
        drawn(&row),
        [
            Drawn::Rounded(
                Rect::new(Point::new(98.0, 53.0), Size::new(96.0, 40.0)),
                20.0,
                SHADOW
            ),
            Drawn::Rounded(
                Rect::new(Point::new(99.0, 52.0), Size::new(94.0, 38.0)),
                19.0,
                SHADOW
            ),
            Drawn::Rounded(
                Rect::new(Point::new(100.0, 51.0), Size::new(92.0, 36.0)),
                18.0,
                SHADOW
            ),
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
            Drawn::Clip(
                Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0)),
                18.0,
                vec![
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
            ),
        ]
    );
}

#[test]
fn a_held_control_looks_held_even_when_it_is_on() {
    let mut row = placed_row();
    row.set_on(0, true);
    row.handle_pointer(&mouse(PointerPhase::Down, 110.0, 60.0));
    assert_eq!(
        inside_the_bar(&row)[0],
        Drawn::Rounded(control(105.0), 13.0, HELD)
    );
}

#[test]
fn a_focused_control_draws_a_ring_inside_its_rectangle() {
    let mut row = placed_row();
    row.set_focused(Some(1));
    let inside = inside_the_bar(&row);
    let Drawn::Stroke(steps, width, colour) = &inside[1] else {
        panic!("expected a ring, not {:?}", inside[1]);
    };
    assert_eq!((*width, *colour), (2.0, FOCUS_RING));
    assert_eq!(steps[0], PathStep::MoveTo(Point::new(146.0, 56.0)));
    assert_eq!(
        inside[2],
        Drawn::Glyphs {
            colour: INK,
            inside: Some(1)
        }
    );
}

#[test]
fn a_disabled_control_draws_its_label_faded_and_no_hover() {
    let mut row = placed_row();
    row.set_enabled(2, false);
    row.handle_pointer(&mouse(PointerPhase::Move, 170.0, 60.0));
    assert_eq!(
        inside_the_bar(&row),
        [
            Drawn::Glyphs {
                colour: INK,
                inside: Some(0)
            },
            Drawn::Glyphs {
                colour: INK,
                inside: Some(1)
            },
            Drawn::Glyphs {
                colour: DISABLED_INK,
                inside: Some(2)
            },
        ]
    );
}

const DOTS_AND_A_LINE: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(0.0, 12.0),
        PictureStep::LineTo(24.0, 12.0),
        PictureStep::Dot(12.0, 6.0, 2.0),
    ],
};

#[test]
fn a_picture_is_scaled_from_its_grid_into_the_middle_of_its_control_and_drawn_in_the_ink() {
    let mut row = Row::new(vec![Button::pictured(DOTS_AND_A_LINE)], Theme::LIGHT);
    row.place_at(Point::new(100.0, 50.0));
    assert_eq!(
        inside_the_bar(&row),
        [
            Drawn::Stroke(
                vec![
                    PathStep::MoveTo(Point::new(112.0, 68.0)),
                    PathStep::LineTo(Point::new(124.0, 68.0)),
                ],
                0.875,
                INK
            ),
            Drawn::Rounded(
                Rect::new(Point::new(117.0, 64.0), Size::new(2.0, 2.0)),
                1.0,
                INK
            ),
        ]
    );
}

#[test]
fn segments_share_a_track_and_the_one_on_is_raised() {
    let mut fonts = Fonts::bundled();
    let theme = Theme::LIGHT;
    let mut row = Row::of_items(
        vec![
            RowItem::Control(Button::segment(&mut fonts, "T1", &theme)),
            RowItem::Control(Button::segment(&mut fonts, "T2", &theme)),
            RowItem::Divider,
        ],
        theme,
    );
    row.place_at(Point::new(100.0, 50.0));
    row.set_on(1, true);
    let inside = inside_the_bar(&row);
    assert_eq!(
        inside[..3],
        [
            Drawn::Rounded(
                Rect::new(Point::new(108.0, 56.0), Size::new(60.0, 24.0)),
                12.0,
                HOVERED
            ),
            Drawn::Line(
                Rect::new(Point::new(173.0, 60.0), Size::new(1.0, 16.0)),
                ink(38)
            ),
            Drawn::Glyphs {
                colour: INK,
                inside: Some(0)
            },
        ]
    );
    assert_eq!(
        inside[3],
        Drawn::Rounded(
            Rect::new(Point::new(140.0, 58.0), Size::new(26.0, 20.0)),
            10.0,
            Colour::opaque(255, 254, 252)
        )
    );
}

#[test]
fn a_faded_row_keeps_part_of_how_opaque_each_colour_is() {
    let row = placed_row();
    let mut display_list = DisplayList::new();
    row.draw_faded(128, &mut display_list);
    assert_eq!(
        display_list.items()[4],
        DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(101.0, 51.0), Size::new(90.0, 34.0)),
            corner_radius: 17.0,
            colour: Colour {
                alpha: 118,
                ..ROW_FILL
            },
        }
    );
}
