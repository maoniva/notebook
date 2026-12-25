use std::sync::Arc;

use drawing::{
    Colour, DisplayItem, DisplayList, FontData, FrameSize, Glyph, GlyphRun, Group, Layer, Path,
    PathStep, RoundedRectShadow,
};
use geometry::{Point, Rect, Scaling, Size};

use crate::drawn::drawn;
use crate::emoji::TEST_EMOJI_FONT;
use crate::stored_image::assert_matches_stored_image;

/// How many device pixels wide and tall the frame of every kind of display item is drawn.
pub const EVERY_KIND_OF_ITEM_SIZE: FrameSize = FrameSize {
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
const GLYPH_IDS: std::ops::RangeInclusive<u32> = 1..=4;

/// One small frame holding every kind of display item, among them a glyph run of each of `fonts`.
pub fn every_kind_of_item(fonts: &[FontData]) -> DisplayList {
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
    display_list.push(DisplayItem::FillPath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(30.0, 12.0)),
            PathStep::LineTo(Point::new(36.0, 12.0)),
            PathStep::CubicTo(
                Point::new(39.0, 12.0),
                Point::new(40.0, 13.0),
                Point::new(40.0, 18.0),
            ),
            PathStep::LineTo(Point::new(30.0, 18.0)),
        ]),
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
    scaled.push(DisplayItem::Group(Group::new(faded).faded(128)));
    DisplayItem::Group(
        Group::new(scaled)
            .scaled(Scaling::new(Point::new(24.0, 24.0), 0.75))
            .layered(Layer {
                key: 1,
                content_number: 1,
                covered: rect(4.0, 20.0, 40.0, 8.0),
            }),
    )
}

fn glyph_run(font: &FontData, index: usize) -> GlyphRun {
    let line = u16::try_from(index % 2).unwrap_or(0);
    GlyphRun {
        font: font.clone(),
        font_size: 9.0,
        normalized_coords: Vec::new(),
        colour: INK,
        origin: Point::new(4.0, 6.0f32.mul_add(f32::from(line), 38.0)),
        glyphs: GLYPH_IDS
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

const BODY_FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");

pub fn fonts() -> [FontData; 2] {
    [
        FontData::new(Arc::new(BODY_FONT), 0),
        FontData::new(Arc::new(std::fs::read(TEST_EMOJI_FONT).unwrap()), 0),
    ]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Held {
    #[default]
    No,
    Yes,
}

#[derive(Debug, Default, PartialEq)]
struct KindsOfItem {
    fill_rect: Held,
    fill_rect_fading_down: Held,
    fill_rect_fading_up: Held,
    fill_rounded_rect: Held,
    rounded_rect_shadow: Held,
    glyph_run: Held,
    stroke_path: Held,
    fill_path: Held,
    clip: Held,
    faded_group: Held,
    scaled_group: Held,
    layer_group: Held,
}

impl KindsOfItem {
    fn note(&mut self, display_list: &DisplayList) {
        for item in display_list.items() {
            match item {
                DisplayItem::FillRect { .. } => self.fill_rect = Held::Yes,
                DisplayItem::FillRectFadingDown { .. } => self.fill_rect_fading_down = Held::Yes,
                DisplayItem::FillRectFadingUp { .. } => self.fill_rect_fading_up = Held::Yes,
                DisplayItem::FillRoundedRect { .. } => self.fill_rounded_rect = Held::Yes,
                DisplayItem::RoundedRectShadow(_) => self.rounded_rect_shadow = Held::Yes,
                DisplayItem::GlyphRun(_) => self.glyph_run = Held::Yes,
                DisplayItem::StrokePath { .. } => self.stroke_path = Held::Yes,
                DisplayItem::FillPath { .. } => self.fill_path = Held::Yes,
                DisplayItem::Clip { items, .. } => {
                    self.clip = Held::Yes;
                    self.note(items);
                }
                DisplayItem::Group(group) => {
                    if group.opacity < u8::MAX {
                        self.faded_group = Held::Yes;
                    }
                    if !group.scaling.is_none() {
                        self.scaled_group = Held::Yes;
                    }
                    if group.layer.is_some() {
                        self.layer_group = Held::Yes;
                    }
                    self.note(&group.items);
                }
                DisplayItem::PlatformViewSlot(_) => {}
            }
        }
    }
}

#[test]
fn the_frame_holds_every_kind_of_display_item() {
    let mut kinds = KindsOfItem::default();
    kinds.note(&every_kind_of_item(&fonts()));
    assert_eq!(
        kinds,
        KindsOfItem {
            fill_rect: Held::Yes,
            fill_rect_fading_down: Held::Yes,
            fill_rect_fading_up: Held::Yes,
            fill_rounded_rect: Held::Yes,
            rounded_rect_shadow: Held::Yes,
            glyph_run: Held::Yes,
            stroke_path: Held::Yes,
            fill_path: Held::Yes,
            clip: Held::Yes,
            faded_group: Held::Yes,
            scaled_group: Held::Yes,
            layer_group: Held::Yes,
        }
    );
}

#[test]
fn the_frame_draws_a_glyph_run_of_each_font_it_is_given() {
    let fonts = fonts();
    let runs: Vec<FontData> = every_kind_of_item(&fonts)
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => Some(glyph_run.font.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(runs, fonts);
}

const _: () = assert!(EVERY_KIND_OF_ITEM_SIZE.width <= 64 && EVERY_KIND_OF_ITEM_SIZE.height <= 64);

#[test]
fn the_frame_draws_as_the_stored_image() {
    let image = drawn(
        &every_kind_of_item(&fonts()),
        EVERY_KIND_OF_ITEM_SIZE.width,
        EVERY_KIND_OF_ITEM_SIZE.height,
    );
    assert_matches_stored_image(&image, "every-kind-of-item");
}
