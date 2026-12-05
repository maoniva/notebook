use drawing::{
    Colour, DisplayItem, DisplayList, FontData, FrameSize, Glyph, GlyphRun, Path, PathStep,
    RoundedRectShadow,
};
use geometry::{Point, Rect, Scaling, Size};

/// How many device pixels wide and tall the warm-up frame is drawn.
pub const WARM_UP_FRAME_SIZE: FrameSize = FrameSize {
    width: 48,
    height: 48,
};

const INK: Colour = Colour::opaque(30, 30, 40);
const SEE_THROUGH: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: 120,
};
const WARM_UP_GLYPH_IDS: std::ops::RangeInclusive<u32> = 1..=4;

/// One small frame holding every kind of display item, among them a glyph run of each of `fonts`.
///
/// A host draws it off the screen before its first frame, so that the graphics card's pipelines are compiled before
/// they are needed.
#[must_use]
pub fn warm_up_frame(fonts: &[FontData]) -> DisplayList {
    let mut display_list = DisplayList::new();
    push_shapes(&mut display_list);
    display_list.push(nested_groups());
    for (index, font) in fonts.iter().enumerate() {
        display_list.push(DisplayItem::GlyphRun(glyph_run(font, index)));
    }
    display_list
}

fn push_shapes(display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: rect(0.0, 0.0, 48.0, 48.0),
        colour: Colour::WHITE,
    });
    display_list.push(DisplayItem::FillRectFadingDown {
        rect: rect(0.0, 0.0, 48.0, 8.0),
        colour: INK,
    });
    display_list.push(DisplayItem::FillRectFadingUp {
        rect: rect(0.0, 40.0, 48.0, 8.0),
        colour: INK,
    });
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: rect(4.0, 4.0, 20.0, 12.0),
        corner_radius: 6.0,
        drop: 2.0,
        blur_deviation: 3.0,
        colour: SEE_THROUGH,
    }));
    display_list.push(DisplayItem::FillRoundedRect {
        rect: rect(4.0, 4.0, 20.0, 12.0),
        corner_radius: 6.0,
        colour: INK,
    });
    display_list.push(DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(28.0, 8.0)),
            PathStep::LineTo(Point::new(36.0, 8.0)),
            PathStep::CubicTo(
                Point::new(40.0, 8.0),
                Point::new(44.0, 12.0),
                Point::new(44.0, 16.0),
            ),
        ]),
        width: 2.0,
        colour: INK,
    });
}

fn nested_groups() -> DisplayItem {
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::FillRect {
        rect: rect(0.0, 20.0, 48.0, 8.0),
        colour: SEE_THROUGH,
    });
    let mut faded = DisplayList::new();
    faded.push(DisplayItem::Clip {
        rect: rect(4.0, 20.0, 40.0, 8.0),
        corner_radius: 4.0,
        items: clipped,
    });
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Faded {
        opacity: 128,
        items: faded,
    });
    DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(24.0, 24.0), 0.75),
        items: scaled,
    }
}

fn glyph_run(font: &FontData, index: usize) -> GlyphRun {
    let line = u16::try_from(index % 2).unwrap_or(0);
    GlyphRun {
        font: font.clone(),
        font_size: 9.0,
        normalized_coords: Vec::new(),
        colour: INK,
        origin: Point::new(4.0, 6.0f32.mul_add(f32::from(line), 38.0)),
        glyphs: WARM_UP_GLYPH_IDS
            .zip([0.0, 9.5, 19.25, 29.0])
            .map(|(id, x)| Glyph {
                id,
                place: Point::new(x, 0.0),
            })
            .collect(),
        label: None,
    }
}

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}
