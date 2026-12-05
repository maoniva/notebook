use std::sync::Arc;

use drawing::{DisplayItem, DisplayList, FontData};
use drawing_skia::{WARM_UP_FRAME_SIZE, warm_up_frame};

use crate::drawn::drawn;
use crate::emoji::TEST_EMOJI_FONT;
use crate::stored_image::assert_matches_stored_image;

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
    clip: Held,
    faded_group: Held,
    scaled_group: Held,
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
                    self.note(&group.items);
                }
            }
        }
    }
}

#[test]
fn the_warm_up_frame_holds_every_kind_of_display_item() {
    let mut kinds = KindsOfItem::default();
    kinds.note(&warm_up_frame(&fonts()));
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
            clip: Held::Yes,
            faded_group: Held::Yes,
            scaled_group: Held::Yes,
        }
    );
}

#[test]
fn the_warm_up_frame_draws_a_glyph_run_of_each_font_it_is_given() {
    let fonts = fonts();
    let runs: Vec<FontData> = warm_up_frame(&fonts)
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => Some(glyph_run.font.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(runs, fonts);
}

const _: () = assert!(WARM_UP_FRAME_SIZE.width <= 64 && WARM_UP_FRAME_SIZE.height <= 64);

#[test]
fn the_warm_up_frame_draws_as_the_stored_image() {
    let image = drawn(
        &warm_up_frame(&fonts()),
        WARM_UP_FRAME_SIZE.width,
        WARM_UP_FRAME_SIZE.height,
    );
    assert_matches_stored_image(&image, "warm-up-frame");
}
