use drawing::{
    Colour, DisplayItem, DisplayList, Glyph, GlyphRun, Group, Path, PathStep, RoundedRectShadow,
};
use drawing_skia::{Image, ProcessorRenderer};
use geometry::{Point, Rect, Vector};
use stored_images::{DrawnOn, compare_pixels};

use super::{
    INK, PAPER, RED, fill, frame_by, keeping_layers, largest_difference, layer, list, rect,
};
use crate::every_kind_of_item::fonts;

const INK_FONT: usize = 0;
const EMOJI_FONT: usize = 1;

const fn see_through(colour: Colour, alpha: u8) -> Colour {
    Colour { alpha, ..colour }
}

fn glyphs(font: usize, colour: Colour, x: f32, y: f32) -> DisplayItem {
    DisplayItem::GlyphRun(GlyphRun {
        font: fonts()[font].clone(),
        font_size: 11.0,
        normalized_coords: Vec::new(),
        colour,
        origin: Point::new(x, y),
        glyphs: (1..=4_u16)
            .map(|id| Glyph {
                id: u32::from(id),
                place: Point::new(8.3 * f32::from(id), 0.0),
            })
            .collect(),
        label: None,
    })
}

const fn shadow() -> DisplayItem {
    DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: rect(4.0, 4.0, 22.0, 12.0),
        corner_radius: 6.0,
        drop: 2.0,
        blur_deviation: 3.0,
        colour: see_through(INK, 120),
    })
}

fn over_paper(items: DisplayList) -> DisplayList {
    let covered = rect(0.0, 0.0, 40.0, 30.0);
    let moved = Group::new(items)
        .layered(layer(2, 1, covered))
        .moved(Vector::new(3.0, 2.0));
    list([
        fill(covered, PAPER),
        fill(rect(0.0, 0.0, 17.0, 30.0), Colour::opaque(120, 170, 91)),
        DisplayItem::Group(moved),
    ])
}

fn clipped(corner_radius: f32, items: DisplayList) -> DisplayList {
    list([DisplayItem::Clip {
        rect: rect(4.0, 3.0, 24.0, 20.0),
        corner_radius,
        items,
    }])
}

fn on_paper_in_the_layer(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let paper = fill(rect(0.0, 0.0, 40.0, 30.0), PAPER);
    list(std::iter::once(paper).chain(items))
}

fn faded_over_paper(items: DisplayList) -> DisplayList {
    let covered = rect(0.0, 0.0, 40.0, 30.0);
    let faded = Group::new(items).layered(layer(2, 1, covered)).faded(150);
    list([fill(covered, PAPER), DisplayItem::Group(faded)])
}

fn overlapping_see_through_rects() -> DisplayList {
    list([
        fill(rect(2.0, 2.0, 16.0, 12.0), see_through(RED, 120)),
        fill(rect(9.0, 7.0, 16.0, 12.0), see_through(INK, 90)),
    ])
}

struct BothWays {
    straight_through: Image,
    from_kept_images: Image,
}

impl BothWays {
    fn of(frame: &DisplayList, scale: f32) -> Self {
        let mut keeping = keeping_layers();
        let from_kept_images = frame_by(&mut keeping, frame, scale);
        assert!(
            !keeping.frame_layers().drawn_again().is_empty(),
            "the layer was drawn from no kept image"
        );
        Self {
            straight_through: frame_by(&mut ProcessorRenderer::new(), frame, scale),
            from_kept_images,
        }
    }

    fn largest_difference(&self) -> u8 {
        largest_difference(&self.straight_through, &self.from_kept_images)
    }

    fn pixels_further_off_than_rounding(&self) -> usize {
        compare_pixels(
            self.straight_through.premultiplied_rgba(),
            self.from_kept_images.premultiplied_rgba(),
            DrawnOn::GraphicsCard,
        )
        .differing
    }
}

fn an_inner_layer_under_two_clips() -> DisplayList {
    let covered = rect(0.0, 0.0, 40.0, 30.0);
    let inner = Group::new(on_paper_in_the_layer([
        glyphs(INK_FONT, INK, 0.0, 14.0),
        shadow(),
    ]))
    .layered(layer(2, 1, covered))
    .moved(Vector::new(3.0, 2.0));
    let clipped_twice = DisplayItem::Clip {
        rect: rect(2.0, 6.0, 30.0, 12.0),
        corner_radius: 0.0,
        items: clipped(0.0, list([DisplayItem::Group(inner)])),
    };
    let outer = Group::new(on_paper_in_the_layer([clipped_twice, shadow()]))
        .layered(layer(1, 1, covered))
        .moved(Vector::new(1.0, 1.0));
    list([DisplayItem::Group(outer)])
}

fn in_a_layer_moved_by(offset: Vector, item: DisplayItem) -> DisplayList {
    let covered = rect(0.0, 0.0, 120.0, 90.0);
    let moved = Group::new(list([item]))
        .layered(layer(2, 1, covered))
        .moved(offset);
    list([fill(covered, PAPER), DisplayItem::Group(moved)])
}

fn slanted_line(from: Point, to: Point, width: f32) -> DisplayItem {
    DisplayItem::StrokePath {
        path: Path::new(vec![PathStep::MoveTo(from), PathStep::LineTo(to)]),
        width,
        colour: INK,
    }
}

#[test]
fn a_layer_at_whole_device_pixels_gives_exactly_the_pixels_of_drawing_it_straight_through() {
    let see_through_rect = || fill(rect(2.0, 2.0, 16.0, 12.0), see_through(RED, 120));
    let frames = [
        (
            "text and a shadow on the layer's own paper",
            over_paper(on_paper_in_the_layer([
                glyphs(INK_FONT, INK, 0.0, 14.0),
                shadow(),
                see_through_rect(),
            ])),
        ),
        (
            "a see-through rectangle",
            over_paper(list([see_through_rect()])),
        ),
        ("a shadow", over_paper(list([shadow()]))),
        (
            "emoji",
            over_paper(list([glyphs(EMOJI_FONT, INK, 0.0, 14.0)])),
        ),
        (
            "a layer under a clip with square corners",
            clipped(
                0.0,
                over_paper(on_paper_in_the_layer([glyphs(INK_FONT, INK, 0.0, 14.0)])),
            ),
        ),
        (
            "an inner layer under two clips with square corners",
            an_inner_layer_under_two_clips(),
        ),
        (
            "a faded layer of see-through rectangles",
            faded_over_paper(overlapping_see_through_rects()),
        ),
        (
            "a faded layer of text",
            faded_over_paper(list([glyphs(INK_FONT, INK, 0.0, 14.0)])),
        ),
    ];
    for (drawn, frame) in frames {
        for scale in [1.0, 2.0, 3.0] {
            assert_eq!(
                BothWays::of(&frame, scale).largest_difference(),
                0,
                "{drawn}, at scale {scale}"
            );
        }
    }
}

#[test]
fn a_layer_of_text_or_overlapping_see_through_items_over_what_lies_beneath_it_differs_by_rounding_alone()
 {
    let frames = [
        (
            "text over a see-through rectangle",
            over_paper(list([
                fill(rect(2.0, 2.0, 26.0, 20.0), see_through(RED, 120)),
                glyphs(INK_FONT, INK, 0.0, 14.0),
            ])),
        ),
        ("text", over_paper(list([glyphs(INK_FONT, INK, 0.0, 14.0)]))),
        (
            "overlapping see-through rectangles",
            over_paper(overlapping_see_through_rects()),
        ),
        (
            "one rectangle under a clip with rounded corners",
            clipped(6.0, over_paper(on_paper_in_the_layer([]))),
        ),
    ];
    for (drawn, frame) in frames {
        for scale in [1.0, 2.0, 3.0] {
            let largest = BothWays::of(&frame, scale).largest_difference();
            assert!(largest <= 2, "{drawn}, at scale {scale}: {largest}");
        }
    }
}

#[test]
fn a_rounded_corner_cuts_a_layer_once_and_lets_none_of_what_its_items_hide_show() {
    let ink_hiding_paper = on_paper_in_the_layer([fill(rect(0.0, 0.0, 40.0, 30.0), INK)]);
    let layer_alone = list([DisplayItem::Clip {
        rect: rect(4.0, 3.0, 24.0, 20.0),
        corner_radius: 6.0,
        items: list([DisplayItem::Group(
            Group::new(ink_hiding_paper).layered(layer(2, 1, rect(0.0, 0.0, 40.0, 30.0))),
        )]),
    }]);

    let from_layers = frame_by(&mut keeping_layers(), &layer_alone, 1.0);

    let brightest_blue = from_layers
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[_, _, blue, _]| *blue)
        .max();
    assert_eq!(brightest_blue, Some(40));
}

const fn at(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn filled_curve(from: Point, line_to: Point, bend: [Point; 2], to: Point) -> DisplayItem {
    DisplayItem::FillPath {
        path: Path::new(vec![
            PathStep::MoveTo(from),
            PathStep::LineTo(line_to),
            PathStep::CubicTo(bend[0], bend[1], to),
        ]),
        colour: INK,
    }
}

const fn rounded(rect: Rect) -> DisplayItem {
    DisplayItem::FillRoundedRect {
        rect,
        corner_radius: 4.0,
        colour: INK,
    }
}

struct EdgesCase {
    drawn: &'static str,
    scale: f32,
    frame: DisplayList,
    largest_difference: u8,
    pixels_further_off_than_rounding: usize,
}

fn lines_moved() -> [EdgesCase; 4] {
    [
        EdgesCase {
            drawn: "a short line",
            scale: 1.0,
            frame: in_a_layer_moved_by(
                Vector::new(2.0, 28.0),
                slanted_line(at(56.0, 43.0), at(49.0, 39.0), 3.0),
            ),
            largest_difference: 59,
            pixels_further_off_than_rounding: 5,
        },
        EdgesCase {
            drawn: "a long line",
            scale: 2.0,
            frame: in_a_layer_moved_by(
                Vector::new(6.0, -7.0),
                slanted_line(at(55.0, 26.0), at(7.0, 8.0), 2.0),
            ),
            largest_difference: 53,
            pixels_further_off_than_rounding: 208,
        },
        EdgesCase {
            drawn: "the line furthest off",
            scale: 3.0,
            frame: in_a_layer_moved_by(
                Vector::new(10.0, -9.0),
                slanted_line(at(53.0, 31.0), at(19.0, 38.0), 2.0),
            ),
            largest_difference: 70,
            pixels_further_off_than_rounding: 63,
        },
        EdgesCase {
            drawn: "the line off in the most pixels",
            scale: 3.0,
            frame: in_a_layer_moved_by(
                Vector::new(5.0, -9.0),
                slanted_line(at(42.0, -3.0), at(-1.0, 40.0), 2.0),
            ),
            largest_difference: 24,
            pixels_further_off_than_rounding: 360,
        },
    ]
}

fn filled_paths_moved() -> [EdgesCase; 2] {
    [
        EdgesCase {
            drawn: "the filled path furthest off",
            scale: 1.0,
            frame: in_a_layer_moved_by(
                Vector::new(6.0, 0.0),
                filled_curve(
                    at(53.0, 15.0),
                    at(13.0, 18.0),
                    [at(2.0, 39.0), at(51.0, 38.0)],
                    at(-9.0, 28.0),
                ),
            ),
            largest_difference: 166,
            pixels_further_off_than_rounding: 88,
        },
        EdgesCase {
            drawn: "the filled path off in the most pixels",
            scale: 3.0,
            frame: in_a_layer_moved_by(
                Vector::new(-20.0, 8.0),
                filled_curve(
                    at(11.0, 5.0),
                    at(61.0, -3.0),
                    [at(-3.0, 24.0), at(25.0, 46.0)],
                    at(52.0, 20.0),
                ),
            ),
            largest_difference: 55,
            pixels_further_off_than_rounding: 335,
        },
    ]
}

fn rounded_rectangles_cut() -> [EdgesCase; 2] {
    [
        EdgesCase {
            drawn: "a rounded rectangle cut by the frame's edge",
            scale: 3.0,
            frame: in_a_layer_moved_by(
                Vector::new(-5.0, -14.0),
                rounded(rect(21.0, -10.0, 21.0, 25.0)),
            ),
            largest_difference: 56,
            pixels_further_off_than_rounding: 20,
        },
        EdgesCase {
            drawn: "a rounded rectangle cut by a clip",
            scale: 3.0,
            frame: clipped(
                0.0,
                in_a_layer_moved_by(
                    Vector::new(14.0, -10.0),
                    rounded(rect(13.0, -3.0, 22.0, 33.0)),
                ),
            ),
            largest_difference: 63,
            pixels_further_off_than_rounding: 10,
        },
    ]
}

#[test]
fn the_edges_of_paths_and_rounded_rectangles_are_no_further_off_than_measured() {
    let cases = lines_moved()
        .into_iter()
        .chain(filled_paths_moved())
        .chain(rounded_rectangles_cut());
    for case in cases {
        let both_ways = BothWays::of(&case.frame, case.scale);
        let largest = both_ways.largest_difference();
        let differing = both_ways.pixels_further_off_than_rounding();
        assert!(
            largest <= case.largest_difference
                && differing <= case.pixels_further_off_than_rounding,
            "{}: {largest} in a channel, {differing} pixels",
            case.drawn
        );
    }
}
