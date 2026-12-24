use std::sync::Arc;

use drawing::{Colour, DisplayItem, DisplayList, FontData, Glyph, GlyphRun};
use geometry::{Point, Rect, Size};
use text_layout::{FontFamily, Fonts, Paragraph, ParagraphStyle, TextColours};

use crate::drawn::{drawn, pixel};
use crate::stored_image::assert_matches_stored_image;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const INK: Colour = Colour::opaque(30, 30, 40);

const fn body(weight: u16) -> ParagraphStyle {
    ParagraphStyle {
        family: FontFamily::Inter,
        font_size: 17,
        line_height: 26,
        weight,
        bold_weight: 700,
    }
}

fn paragraph_drawn_at(
    fonts: &mut Fonts,
    text: &str,
    style: ParagraphStyle,
    width: u16,
) -> DisplayList {
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain(text, style), width);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::new(20.0, 12.0),
        TextColours {
            ink: INK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    display_list
}

#[test]
fn a_paragraph_draws_as_the_stored_image() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::default(), Size::new(400.0, 128.0)),
        colour: Colour::WHITE,
    });
    for item in paragraph_drawn_at(&mut Fonts::bundled(), SAMPLE, body(400), 360).into_items() {
        display_list.push(item);
    }
    assert_matches_stored_image(&drawn(&display_list, 400, 128), "paragraph");
}

fn ink_of(display_list: &DisplayList) -> u32 {
    drawn(display_list, 120, 50)
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| u32::from(pixel[3]))
        .sum()
}

#[test]
fn a_variable_font_draws_heavier_as_its_weight_axis_rises() {
    let mut fonts = Fonts::bundled();
    let inks: Vec<u32> = [400, 550, 700]
        .into_iter()
        .map(|weight| {
            ink_of(&paragraph_drawn_at(
                &mut fonts,
                "Hamburg",
                body(weight),
                100,
            ))
        })
        .collect();
    assert_eq!(inks, [60_915, 78_055, 96_404]);
}

fn glyph_run_of(font: FontData, ids: [u32; 3]) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::GlyphRun(GlyphRun {
        font,
        font_size: 17.0,
        normalized_coords: Vec::new(),
        colour: INK,
        origin: Point::new(4.0, 30.0),
        glyphs: ids
            .into_iter()
            .zip([0.0, 20.0, 40.0])
            .map(|(id, x)| Glyph {
                id,
                place: Point::new(x, 0.0),
            })
            .collect(),
        label: None,
    }));
    display_list
}

const BODY_FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter-Latin.ttf");

fn inked_bands(display_list: &DisplayList) -> [bool; 3] {
    let image = drawn(display_list, 70, 40);
    [4, 24, 44].map(|band_left| {
        (0..40).any(|y| (band_left..band_left + 20).any(|x| pixel(&image, x, y)[3] != 0))
    })
}

#[test]
fn each_glyph_of_a_run_inks_its_own_place() {
    let display_list = glyph_run_of(FontData::new(Arc::new(BODY_FONT), 0), [36, 37, 38]);
    assert_eq!(inked_bands(&display_list), [true, true, true]);
}

#[test]
fn a_glyph_run_whose_font_skia_cannot_read_is_left_blank() {
    let not_a_font = FontData::new(Arc::new(b"not a font".as_slice()), 0);
    assert_eq!(
        inked_bands(&glyph_run_of(not_a_font, [36, 37, 38])),
        [false, false, false]
    );
}

#[test]
fn a_glyph_whose_id_is_beyond_skias_glyph_ids_is_left_blank_and_the_others_drawn() {
    let display_list = glyph_run_of(FontData::new(Arc::new(BODY_FONT), 0), [36, 70_000, 38]);
    assert_eq!(inked_bands(&display_list), [true, false, true]);
}
