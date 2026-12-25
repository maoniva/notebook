use std::sync::Arc;

use drawing::{
    Colour, DisplayItem, DisplayList, FontData, Glyph, GlyphRun, Group, Layer, Path, PathStep,
    RoundedRectShadow,
};
use geometry::{Point, Rect, Scaling, Size, Turn, Vector};

const INK: Colour = Colour::opaque(28, 27, 24);

const fn square(side: f32) -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(side, side))
}

fn holding(item: DisplayItem) -> Group {
    let mut items = DisplayList::new();
    items.push(item);
    Group::new(items)
}

const fn filled(side: f32) -> DisplayItem {
    DisplayItem::FillRect {
        rect: square(side),
        colour: INK,
    }
}

fn run_of(font: &FontData, glyph: u32, label: Option<u128>) -> DisplayItem {
    DisplayItem::GlyphRun(GlyphRun {
        font: font.clone(),
        font_size: 15.0,
        normalized_coords: vec![0, 8847],
        colour: INK,
        origin: Point::new(0.0, 0.0),
        glyphs: [Glyph {
            id: glyph,
            place: Point::new(0.0, 0.0),
        }]
        .into(),
        label,
    })
}

fn font() -> FontData {
    FontData::new(Arc::new([1_u8, 2, 3]), 0)
}

fn line_to(x: f32) -> Path {
    Path::new(vec![
        PathStep::MoveTo(Point::new(0.0, 0.0)),
        PathStep::LineTo(Point::new(x, 0.0)),
    ])
}

const fn shadow(drop: f32) -> DisplayItem {
    DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: square(4.0),
        corner_radius: 1.0,
        drop,
        blur_deviation: 2.0,
        colour: INK,
    })
}

fn clip(side: f32) -> DisplayItem {
    DisplayItem::Clip {
        rect: square(4.0),
        corner_radius: 1.0,
        items: holding(filled(side)).items,
    }
}

fn layered(content_number: u64) -> Group {
    holding(filled(4.0)).layered(Layer {
        key: 7,
        content_number,
        covered: square(4.0),
    })
}

#[test]
fn groups_that_draw_the_same_from_items_of_their_own_have_one_fingerprint() {
    let font = font();
    let drawn = || {
        let mut items = DisplayList::new();
        for item in [
            filled(4.0),
            shadow(6.0),
            clip(2.0),
            run_of(&font, 1, None),
            DisplayItem::Group(holding(filled(3.0))),
        ] {
            items.push(item);
        }
        Group::new(items).moved(Vector::new(8.0, 8.0))
    };

    assert_eq!(drawn().fingerprint(), drawn().fingerprint());
}

#[test]
fn every_difference_a_renderer_would_draw_gives_another_fingerprint() {
    let font = font();
    let stroke = |x: f32, width: f32| DisplayItem::StrokePath {
        path: line_to(x),
        width,
        colour: INK,
    };
    let groups = [
        Group::new(DisplayList::new()),
        holding(filled(4.0)),
        holding(filled(5.0)),
        holding(filled(4.0)).moved(Vector::new(0.0, 1.0)),
        holding(filled(4.0)).faded(128),
        holding(filled(4.0)).scaled(Scaling::new(Point::new(0.0, 0.0), 2.0)),
        holding(filled(4.0)).turned(Turn {
            about: Point::new(0.0, 0.0),
            degrees: 90.0,
        }),
        layered(1),
        holding(DisplayItem::FillRect {
            rect: square(4.0),
            colour: Colour::opaque(0, 0, 0),
        }),
        holding(DisplayItem::FillRectFadingDown {
            rect: square(4.0),
            colour: INK,
        }),
        holding(DisplayItem::FillRoundedRect {
            rect: square(4.0),
            corner_radius: 1.0,
            colour: INK,
        }),
        holding(shadow(6.0)),
        holding(shadow(7.0)),
        holding(clip(2.0)),
        holding(clip(3.0)),
        holding(stroke(3.0, 1.0)),
        holding(stroke(4.0, 1.0)),
        holding(stroke(3.0, 2.0)),
        holding(DisplayItem::FillPath {
            path: line_to(3.0),
            colour: INK,
        }),
        holding(run_of(&font, 1, None)),
        holding(run_of(&font, 2, None)),
        holding(run_of(&FontData::new(Arc::new([1_u8, 2, 3]), 1), 1, None)),
        holding(DisplayItem::Group(holding(filled(4.0)))),
    ];

    for (index, group) in groups.iter().enumerate() {
        for other in &groups[index + 1..] {
            assert_ne!(
                group.fingerprint(),
                other.fingerprint(),
                "{group:?} and {other:?}"
            );
        }
    }
}

#[test]
fn a_layer_s_content_number_and_a_glyph_run_s_label_leave_the_fingerprint_as_it_is() {
    let font = font();

    assert_eq!(layered(1).fingerprint(), layered(2).fingerprint());
    assert_eq!(
        holding(run_of(&font, 1, None)).fingerprint(),
        holding(run_of(&font, 1, Some(9))).fingerprint()
    );
}
