use drawing::{Colour, DisplayItem, DisplayList, FrameSize};
use drawing_vello::ProcessorRenderer;
use drawing_vello::measuring::skia::draw_on_processor;
use geometry::{Point, Rect, Scale, Size};
use text_layout::{Fonts, Paragraph, ParagraphStyle, TextColours};

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";
const SIZE: FrameSize = FrameSize {
    width: 400,
    height: 160,
};
const INK: Colour = Colour::opaque(30, 30, 40);
const BAND: Colour = Colour::opaque(200, 60, 20);

fn page_with_a_band_and_a_paragraph() -> (DisplayList, usize) {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(
        Paragraph::plain(
            SAMPLE,
            ParagraphStyle {
                font_size: 17,
                line_height: 26,
                weight: 400,
                bold_weight: 700,
            },
        ),
        360,
    );
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::default(), Size::new(400.0, 160.0)),
        colour: Colour::WHITE,
    });
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 128.0), Size::new(400.0, 32.0)),
        colour: BAND,
    });
    paragraph.draw(
        Point::new(20.0, 12.0),
        TextColours {
            ink: INK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    let glyphs = display_list
        .items()
        .iter()
        .map(|item| match item {
            DisplayItem::GlyphRun(run) => run.glyphs.len(),
            _ => 0,
        })
        .sum();
    (display_list, glyphs)
}

fn ink_in_each_row(pixels: &[u8]) -> Vec<f64> {
    pixels
        .chunks(usize::from(SIZE.width) * 4)
        .take(128)
        .map(|row| {
            row.as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| f64::from(255 - pixel[0]) / 225.0)
                .sum()
        })
        .collect()
}

#[test]
fn skia_draws_the_fills_and_every_glyph_of_a_display_list_where_vello_draws_them() {
    let (display_list, glyph_count) = page_with_a_band_and_a_paragraph();
    let vello = ProcessorRenderer::new().draw(&display_list, SIZE.width, SIZE.height);

    let (skia, drawn) = draw_on_processor(&display_list, Scale(1.0), SIZE).unwrap();

    if let Ok(folder) = std::env::var("SKIA_CHECK_IMAGES") {
        for (name, pixels) in [
            ("vello", vello.premultiplied_rgba()),
            ("skia", skia.as_slice()),
        ] {
            let file = std::fs::File::create(format!("{folder}/{name}.png")).unwrap();
            let mut encoder =
                png::Encoder::new(file, u32::from(SIZE.width), u32::from(SIZE.height));
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(pixels)
                .unwrap();
        }
    }
    assert_eq!(drawn.glyphs, glyph_count);
    assert_eq!(drawn.glyphs_skipped, 0);
    assert_eq!(drawn.shapes, 2);
    let pixel = |x: usize, y: usize| &skia[(y * usize::from(SIZE.width) + x) * 4..][..4];
    assert_eq!(pixel(200, 144), [200, 60, 20, 255]);
    assert_eq!(pixel(2, 2), [255, 255, 255, 255]);
    let (vello_rows, skia_rows) = (
        ink_in_each_row(vello.premultiplied_rgba()),
        ink_in_each_row(&skia),
    );
    let (vello_ink, skia_ink): (f64, f64) = (vello_rows.iter().sum(), skia_rows.iter().sum());
    assert!(vello_ink > 2000.0, "vello drew {vello_ink} pixels of ink");
    assert!(
        (skia_ink - vello_ink).abs() < vello_ink * 0.2,
        "Skia drew {skia_ink} pixels of ink and vello {vello_ink}"
    );
    for (row, (vello_row, skia_row)) in vello_rows.iter().zip(&skia_rows).enumerate() {
        assert!(
            (vello_row - skia_row).abs() < vello_row.mul_add(0.25, 3.0),
            "row {row}: Skia drew {skia_row} pixels of ink and vello {vello_row}"
        );
    }
}
