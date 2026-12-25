use drawing::{Colour, DisplayItem, GlyphRun};
use geometry::Point;
use skia_safe::font::Edging;
use skia_safe::font_arguments::VariationPosition;
use skia_safe::font_arguments::variation_position::Coordinate;
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, Data, Font, FontArguments, FontHinting, FontMgr,
    FourByteTag, ImageInfo, Paint,
};
use text_layout::{FontFamily, Fonts, Paragraph, ParagraphStyle, TextColours};

use crate::drawn::drawn;

const WIDTH: u16 = 120;
const HEIGHT: u16 = 50;

fn hamburg_at(family: FontFamily, weight: u16) -> drawing::DisplayList {
    let paragraph = Fonts::bundled().lay_out_paragraph(
        Paragraph::plain(
            "Hamburg",
            ParagraphStyle {
                family,
                font_size: 17,
                line_height: 26,
                weight,
                bold_weight: 700,
            },
        ),
        WIDTH,
    );
    let mut display_list = drawing::DisplayList::new();
    paragraph.draw(
        Point::new(10.0, 12.0),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    display_list
}

fn only_glyph_run(display_list: &drawing::DisplayList) -> &GlyphRun {
    let [DisplayItem::GlyphRun(glyph_run)] = display_list.items() else {
        panic!("a plain word draws as one glyph run");
    };
    glyph_run
}

fn drawn_by_skia_at_design_weight(glyph_run: &GlyphRun, weight: f32) -> Vec<u8> {
    let typeface = FontMgr::custom_empty()
        .unwrap()
        .new_from_data(Data::new_copy(glyph_run.font.bytes()), 0)
        .unwrap()
        .clone_with_arguments(&FontArguments::new().set_variation_design_position(
            VariationPosition {
                coordinates: &[
                    Coordinate {
                        axis: FourByteTag::from_chars('o', 'p', 's', 'z'),
                        value: 14.0,
                    },
                    Coordinate {
                        axis: FourByteTag::from_chars('w', 'g', 'h', 't'),
                        value: weight,
                    },
                ],
            },
        ))
        .unwrap();
    let mut font = Font::from_typeface(typeface, glyph_run.font_size);
    font.set_hinting(FontHinting::None);
    font.set_subpixel(true);
    font.set_baseline_snap(false);
    font.set_edging(Edging::AntiAlias);
    let ids: Vec<u16> = glyph_run
        .glyphs
        .iter()
        .map(|glyph| u16::try_from(glyph.id).unwrap())
        .collect();
    let places: Vec<skia_safe::Point> = glyph_run
        .glyphs
        .iter()
        .map(|glyph| skia_safe::Point::new(glyph.place.x, glyph.place.y))
        .collect();
    let mut pixels = vec![0; usize::from(WIDTH) * usize::from(HEIGHT) * 4];
    let info = ImageInfo::new(
        (i32::from(WIDTH), i32::from(HEIGHT)),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let canvas = Canvas::from_raster_direct(&info, &mut pixels, None, None).unwrap();
    canvas.clear(Color::TRANSPARENT);
    let mut paint = Paint::default();
    paint.set_color(Color::BLACK);
    paint.set_anti_alias(true);
    canvas.draw_glyphs_at(
        &ids,
        places.as_slice(),
        (glyph_run.origin.x, glyph_run.origin.y),
        &font,
        &paint,
    );
    drop(canvas);
    pixels
}

#[test]
fn a_variable_font_draws_as_skia_does_with_its_axes_set_to_the_weights_they_say() {
    for (family, weight, design_weight) in [
        (FontFamily::Inter, 550, 550.0),
        (FontFamily::Inter, 700, 700.0),
        (FontFamily::EbGaramond, 550, 550.0),
        (FontFamily::EbGaramond, 700, 700.0),
    ] {
        let display_list = hamburg_at(family, weight);
        let glyph_run = only_glyph_run(&display_list);
        let drawn_pixels = drawn(&display_list, WIDTH, HEIGHT)
            .premultiplied_rgba()
            .to_vec();
        assert_eq!(
            drawn_pixels,
            drawn_by_skia_at_design_weight(glyph_run, design_weight)
        );
    }
}

#[test]
fn a_variable_font_draws_weight_550_unlike_weight_700() {
    let at_550 = drawn(&hamburg_at(FontFamily::Inter, 550), WIDTH, HEIGHT)
        .premultiplied_rgba()
        .to_vec();
    let at_700 = drawn(&hamburg_at(FontFamily::Inter, 700), WIDTH, HEIGHT)
        .premultiplied_rgba()
        .to_vec();

    assert_ne!(at_550, at_700);
}

#[test]
fn a_variable_font_draws_unlike_the_weight_its_coordinate_gives_without_its_avar_table() {
    let display_list = hamburg_at(FontFamily::Inter, 550);
    let glyph_run = only_glyph_run(&display_list);
    assert_eq!(glyph_run.normalized_coords, [0, 4423]);
    let weight_without_avar = 534.979_25;
    let drawn_pixels = drawn(&display_list, WIDTH, HEIGHT)
        .premultiplied_rgba()
        .to_vec();
    assert_ne!(
        drawn_pixels,
        drawn_by_skia_at_design_weight(glyph_run, weight_without_avar)
    );
}
