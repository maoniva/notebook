use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList, Group, PathStep, RoundedRectShadow};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};
use host_contract::{HostTime, PointerPhase};
use interface_kit::{Button, Picture, PictureStep, Row, RowItem, Theme};
use text_layout::Fonts;

use crate::support::{mouse, row_of};

#[derive(Debug, PartialEq)]
enum Drawn {
    Rounded(Rect, f32, Colour),
    Shadow(RoundedRectShadow),
    Line(Rect, Colour),
    Stroke(Vec<PathStep>, f32, Colour),
    Glyphs {
        colour: Colour,
        inside: Option<usize>,
    },
    Clip(Rect, f32, Vec<Self>),
    Group(u8, Vec<Self>),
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
    alpha: 33,
};
const ROW_FILL: Colour = Colour {
    red: 255,
    green: 254,
    blue: 252,
    alpha: 235,
};
const ROW_EDGE: Colour = ink(31);
const HOVERED: Colour = Colour::opaque(241, 240, 237);
const ON: Colour = Colour::opaque(229, 228, 225);
const HELD: Colour = Colour::opaque(223, 222, 219);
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
            DisplayItem::RoundedRectShadow(shadow) => Drawn::Shadow(*shadow),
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
            DisplayItem::Group(group) => {
                assert_eq!(group.offset, Vector::new(0.0, 0.0));
                assert_eq!(group.scaling, Scaling::NONE);
                assert_eq!(group.turn, Turn::NONE);
                assert_eq!(group.layer, None);
                Drawn::Group(group.opacity, drawn_items(group.items.items(), controls))
            }
            DisplayItem::FillRectFadingDown { .. }
            | DisplayItem::FillRectFadingUp { .. }
            | DisplayItem::PlatformViewSlot(_) => {
                panic!("a row of controls draws no fade into the paper")
            }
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
fn a_row_draws_its_soft_shadow_glass_and_edge_then_its_controls_clipped_to_the_bar() {
    let mut row = placed_row();
    row.set_on(0, true);
    row.handle_pointer(&mouse(PointerPhase::Move, 140.0, 60.0));
    assert_eq!(
        drawn(&row)[..2],
        [
            Drawn::Shadow(RoundedRectShadow {
                rect: Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0)),
                corner_radius: 18.0,
                drop: 6.0,
                blur_deviation: 16.0,
                colour: SHADOW,
            }),
            Drawn::Rounded(
                Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0)),
                18.0,
                ROW_FILL
            ),
        ]
    );
    let Drawn::Stroke(edge, 1.0, ROW_EDGE) = &drawn(&row)[2] else {
        panic!("expected the hairline edge third");
    };
    assert_eq!(edge[0], PathStep::MoveTo(Point::new(118.0, 50.5)));
    assert_eq!(
        drawn(&row)[3..],
        [Drawn::Clip(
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
        ),]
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
    let mut row = Row::new(
        vec![Button::pictured("Dots", DOTS_AND_A_LINE)],
        Theme::LIGHT,
    );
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
            RowItem::Control(Button::segment(&mut fonts, "Large Heading", "T1", &theme)),
            RowItem::Control(Button::segment(&mut fonts, "Small Heading", "T2", &theme)),
            RowItem::Divider,
        ],
        theme,
    );
    row.place_at(Point::new(100.0, 50.0));
    row.set_on(1, true);
    let inside = inside_the_bar(&row);
    assert_eq!(
        inside[..5],
        [
            Drawn::Rounded(
                Rect::new(Point::new(108.0, 56.0), Size::new(60.0, 24.0)),
                12.0,
                HOVERED
            ),
            Drawn::Rounded(
                Rect::new(Point::new(140.0, 58.0), Size::new(26.0, 20.0)),
                10.0,
                Colour::opaque(255, 254, 252)
            ),
            Drawn::Glyphs {
                colour: INK,
                inside: Some(0)
            },
            Drawn::Glyphs {
                colour: INK,
                inside: Some(1)
            },
            Drawn::Line(
                Rect::new(Point::new(173.0, 60.0), Size::new(1.0, 16.0)),
                ink(38)
            ),
        ]
    );
}

#[test]
fn the_raised_fill_slides_to_a_newly_chosen_segment_easing_out_from_where_it_is_drawn() {
    let mut fonts = Fonts::bundled();
    let theme = Theme::LIGHT;
    let mut row = Row::new(
        ["T1", "T2", "Aa"]
            .iter()
            .map(|text| Button::segment(&mut fonts, text, text, &theme))
            .collect(),
        theme,
    );
    row.place_at(Point::new(100.0, 50.0));
    let at = |millis| HostTime(Duration::from_millis(millis));
    let raised_left = |row: &Row| row.segment_choice_rects()[0].origin.x;
    row.advance(at(0));
    row.set_on(0, true);
    row.slide_segment_choices();
    assert_eq!(raised_left(&row), 110.0);
    assert!(row.is_still());
    row.advance(at(1000));
    row.set_on(0, false);
    row.set_on(2, true);
    row.slide_segment_choices();
    assert_eq!(raised_left(&row), 110.0);
    assert!(!row.is_still());
    row.advance(at(1110));
    assert_eq!(raised_left(&row), 162.5);
    row.set_on(2, false);
    row.set_on(1, true);
    row.slide_segment_choices();
    row.advance(at(1220));
    assert_eq!(raised_left(&row), 142.8125);
    row.advance(at(1330));
    assert_eq!(raised_left(&row), 140.0);
    assert!(row.is_still());
    row.forget_segment_choices();
    row.set_on(1, false);
    row.set_on(2, true);
    row.slide_segment_choices();
    assert_eq!(raised_left(&row), 170.0);
    assert!(row.is_still());
}

#[test]
fn a_faded_row_is_the_whole_row_laid_over_what_is_behind_at_part_of_its_opacity() {
    let row = placed_row();
    let mut faded = DisplayList::new();
    row.draw_faded(128, &mut faded);
    assert_eq!(faded.items().len(), 1);
    let DisplayItem::Group(Group { opacity, items, .. }) = &faded.items()[0] else {
        panic!(
            "expected the row in one faded item, not {:?}",
            faded.items()[0]
        );
    };
    assert_eq!(*opacity, 128);
    assert_eq!(
        items.items()[1],
        DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(100.0, 50.0), Size::new(92.0, 36.0)),
            corner_radius: 18.0,
            colour: ROW_FILL,
        }
    );
}
