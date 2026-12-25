use drawing::{
    Colour, DisplayItem, DisplayList, Glyph, GlyphRun, Group, Path, PathStep, RoundedRectShadow,
};
use drawing_skia::ProcessorRenderer;
use geometry::{Point, Vector};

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

fn stroke() -> DisplayItem {
    DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(3.0, 3.0)),
            PathStep::LineTo(Point::new(20.5, 14.0)),
        ]),
        width: 1.75,
        colour: INK,
    }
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

fn largest_difference_between_the_two_ways(frame: &DisplayList, scale: f32) -> u8 {
    largest_difference(
        &frame_by(&mut ProcessorRenderer::new(), frame, scale),
        &frame_by(&mut keeping_layers(), frame, scale),
    )
}

#[test]
fn a_layer_at_whole_device_pixels_gives_exactly_the_pixels_of_drawing_it_straight_through() {
    let see_through_rect = || fill(rect(2.0, 2.0, 16.0, 12.0), see_through(RED, 120));
    let frames = [
        (
            "text, a line and a shadow on the layer's own paper",
            over_paper(on_paper_in_the_layer([
                glyphs(INK_FONT, INK, 0.0, 14.0),
                stroke(),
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
            "an inner layer under a clip with square corners",
            clipped(
                0.0,
                over_paper(on_paper_in_the_layer([glyphs(INK_FONT, INK, 0.0, 14.0)])),
            ),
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
                largest_difference_between_the_two_ways(&frame, scale),
                0,
                "{drawn}, at scale {scale}"
            );
        }
    }
}

#[test]
fn a_layer_with_smooth_edges_or_overlapping_see_through_items_over_what_lies_beneath_it_differs_by_rounding_alone()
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
        ("a line", over_paper(list([stroke()]))),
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
            let largest = largest_difference_between_the_two_ways(&frame, scale);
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
