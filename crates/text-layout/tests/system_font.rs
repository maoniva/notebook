use std::path::PathBuf;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::Point;
use text_layout::{
    FontFamily, Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange, TextColours,
    TextStyle,
};

use crate::paragraph::BODY;

const SYSTEM: ParagraphStyle = ParagraphStyle {
    family: FontFamily::System,
    ..BODY
};
const INTER_LATIN_FILE_BYTES: usize = 127_304;
const EB_GARAMOND_FILE_BYTES: usize = 272_492;
const EB_GARAMOND_ITALIC_FILE_BYTES: usize = 214_200;

fn font_file(name: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts")).join(name)
}

fn fonts_with_system_font(upright: &str, italic: &str) -> Fonts {
    let mut fonts = Fonts::bundled();
    fonts.name_system_font_files(&font_file(upright), &font_file(italic));
    fonts
}

fn eb_garamond_as_the_system_font() -> Fonts {
    fonts_with_system_font("EBGaramond.ttf", "EBGaramond-Italic.ttf")
}

fn inter_as_the_system_font() -> Fonts {
    fonts_with_system_font("Inter-Latin.ttf", "Inter-Latin-Italic.ttf")
}

fn font_files_and_axes(paragraph: &ParagraphLayout) -> Vec<(usize, Vec<(String, f32)>)> {
    let mut display_list = DisplayList::new();
    let colours = TextColours {
        ink: Colour::BLACK,
        highlight: Colour::WHITE,
    };
    paragraph.draw(Point::new(0.0, 0.0), colours, &mut display_list);
    display_list
        .items()
        .iter()
        .map(|item| {
            let DisplayItem::GlyphRun(run) = item else {
                panic!("plain, bold and italic text draws glyphs alone");
            };
            let axes = run
                .font
                .variation_axis_values(&run.normalized_coords)
                .into_iter()
                .map(|axis| {
                    (
                        String::from_utf8_lossy(&axis.tag).into_owned(),
                        axis.value.round(),
                    )
                })
                .collect();
            (run.font.bytes().len(), axes)
        })
        .collect()
}

fn axes(optical_size: f32, weight: f32) -> Vec<(String, f32)> {
    vec![
        ("opsz".to_owned(), optical_size),
        ("wght".to_owned(), weight),
    ]
}

#[test]
fn the_system_font_is_drawn_from_the_upright_and_the_italic_file_the_host_names() {
    let paragraph = eb_garamond_as_the_system_font().lay_out_paragraph(
        Paragraph {
            styled_ranges: &[StyledRange {
                range: 4..8,
                style: TextStyle::ITALIC,
            }],
            ..Paragraph::plain("Notebook", SYSTEM)
        },
        360,
    );

    let files: Vec<usize> = font_files_and_axes(&paragraph)
        .into_iter()
        .map(|(bytes, _)| bytes)
        .collect();
    assert_eq!(
        files,
        [EB_GARAMOND_FILE_BYTES, EB_GARAMOND_ITALIC_FILE_BYTES]
    );
}

#[test]
fn the_system_font_is_set_at_the_optical_size_of_its_text_size_and_at_its_weights() {
    let mut fonts = inter_as_the_system_font();
    let drawn = [(13, 300), (17, 400), (26, 650), (40, 400)].map(|(font_size, weight)| {
        let style = ParagraphStyle {
            font_size,
            weight,
            ..SYSTEM
        };
        font_files_and_axes(&fonts.lay_out_paragraph(Paragraph::plain("Note", style), 360))
    });

    assert_eq!(
        drawn,
        [(14.0, 300.0), (17.0, 400.0), (26.0, 650.0), (32.0, 400.0)].map(
            |(optical_size, weight)| vec![(INTER_LATIN_FILE_BYTES, axes(optical_size, weight))]
        )
    );
}

#[test]
fn inter_keeps_its_optical_size_beside_the_system_font() {
    let mut fonts = inter_as_the_system_font();
    let _ = fonts.lay_out_paragraph(Paragraph::plain("Note", SYSTEM), 360);

    let inter = fonts.lay_out_paragraph(Paragraph::plain("Note", BODY), 360);

    assert_eq!(
        inter.width(),
        Fonts::bundled()
            .lay_out_paragraph(Paragraph::plain("Note", BODY), 360)
            .width()
    );
}

#[test]
fn the_system_font_is_laid_out_as_inter_where_the_host_names_no_file_or_none_it_can_read() {
    let not_there = "no-such-font.ttf";
    let not_a_font = "EBGaramond-OFL.txt";
    let as_inter = Fonts::bundled().lay_out_paragraph(Paragraph::plain("Notebook", BODY), 360);

    for mut fonts in [
        Fonts::bundled(),
        fonts_with_system_font(not_there, not_there),
        fonts_with_system_font("EBGaramond.ttf", not_there),
        fonts_with_system_font("EBGaramond.ttf", not_a_font),
    ] {
        let paragraph = fonts.lay_out_paragraph(Paragraph::plain("Notebook", SYSTEM), 360);
        assert_eq!(paragraph.width(), as_inter.width());
        assert_eq!(
            font_files_and_axes(&paragraph),
            font_files_and_axes(&as_inter)
        );
        assert_eq!(fonts.font_data().len(), 4);
    }
}

#[test]
fn the_system_font_is_among_the_fonts_only_once_a_paragraph_asks_for_it() {
    let mut fonts = eb_garamond_as_the_system_font();
    let _ = fonts.lay_out_paragraph(Paragraph::plain("Note", BODY), 360);
    assert_eq!(fonts.font_data().len(), 4);

    for _ in 0..2 {
        let _ = fonts.lay_out_paragraph(Paragraph::plain("Note", SYSTEM), 360);
        assert_eq!(fonts.font_data().len(), 6);
    }
}

#[test]
fn the_system_fonts_files_change_the_fingerprint_of_what_is_laid_out_in_it_alone() {
    let bundled = Fonts::bundled().layout_fingerprint_in(FontFamily::Inter);
    let mut one_version = eb_garamond_as_the_system_font();
    let mut another_version = inter_as_the_system_font();

    for family in [FontFamily::Inter, FontFamily::EbGaramond] {
        assert_eq!(one_version.layout_fingerprint_in(family), bundled);
    }
    let in_one_version = one_version.layout_fingerprint_in(FontFamily::System);
    let in_another_version = another_version.layout_fingerprint_in(FontFamily::System);
    assert_ne!(in_one_version, bundled);
    assert_ne!(in_one_version, in_another_version);
    assert_eq!(
        one_version.layout_fingerprint_in(FontFamily::Inter),
        bundled
    );
    assert_eq!(
        Fonts::bundled().layout_fingerprint_in(FontFamily::System),
        bundled
    );
}
