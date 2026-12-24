use drawing::{Colour, DisplayItem, DisplayList};
use geometry::Point;
use text_layout::{
    CaretOffset, FontFamily, Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange,
    TextColours, TextStyle,
};

use crate::paragraph::BODY;

const GARAMOND: ParagraphStyle = ParagraphStyle {
    family: FontFamily::EbGaramond,
    ..BODY
};
const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";
const UPRIGHT_FILE_BYTES: usize = 272_492;
const ITALIC_FILE_BYTES: usize = 214_200;
const INTER_LATIN_FILE_BYTES: usize = 127_304;
const INTER_LATIN_EXT_FILE_BYTES: usize = 268_772;

fn lay_out(text: &str, text_style: TextStyle, style: ParagraphStyle) -> ParagraphLayout {
    Fonts::bundled().lay_out_paragraph(
        Paragraph {
            styled_ranges: &[StyledRange {
                range: 0..text.len(),
                style: text_style,
            }],
            ..Paragraph::plain(text, style)
        },
        360,
    )
}

fn line_starts(paragraph: &ParagraphLayout) -> Vec<usize> {
    paragraph
        .lines()
        .iter()
        .map(|line| line.text_range.start)
        .collect()
}

fn caret_xs<const N: usize>(paragraph: &ParagraphLayout, offsets: [usize; N]) -> [f32; N] {
    offsets.map(|offset| paragraph.caret_place(CaretOffset::after(offset)).x)
}

fn font_files_and_weights(paragraph: &ParagraphLayout) -> Vec<(usize, Vec<i16>)> {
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
            (run.font.bytes().len(), run.normalized_coords.clone())
        })
        .collect()
}

#[test]
fn eb_garamond_breaks_lines_and_places_the_caret_by_its_own_widths() {
    let paragraph = lay_out(SAMPLE, TextStyle::PLAIN, GARAMOND);

    assert_eq!(line_starts(&paragraph), [0, 55, 102]);
    assert_eq!(
        caret_xs(&paragraph, [1, 8, 14]),
        [13.464_001, 67.150_01, 105.927]
    );
    assert_eq!(
        font_files_and_weights(&paragraph)[0],
        (UPRIGHT_FILE_BYTES, vec![])
    );
}

#[test]
fn italic_eb_garamond_breaks_lines_and_places_the_caret_by_its_own_widths() {
    let paragraph = lay_out(SAMPLE, TextStyle::ITALIC, GARAMOND);

    assert_eq!(line_starts(&paragraph), [0, 57, 109]);
    assert_eq!(caret_xs(&paragraph, [1, 8, 14]), [13.107, 57.851, 92.735]);
    assert_eq!(
        font_files_and_weights(&paragraph)[0],
        (ITALIC_FILE_BYTES, vec![])
    );
}

#[test]
fn bold_eb_garamond_breaks_lines_and_places_the_caret_by_its_own_widths() {
    let paragraph = lay_out(SAMPLE, TextStyle::BOLD, GARAMOND);

    assert_eq!(line_starts(&paragraph), [0, 44, 95]);
    assert_eq!(
        caret_xs(&paragraph, [1, 8, 14]),
        [13.328_001, 70.346_01, 112.931_01]
    );
    assert_eq!(
        font_files_and_weights(&paragraph)[0],
        (UPRIGHT_FILE_BYTES, vec![13_435])
    );
}

#[test]
fn the_caret_stands_between_the_letters_of_a_ligature() {
    let paragraph = lay_out("fish", TextStyle::PLAIN, GARAMOND);

    assert_eq!(
        caret_xs(&paragraph, [0, 1, 2, 4]),
        [0.0, 4.403_000_4, 8.806_001, 23.052_002]
    );
}

#[test]
fn a_character_eb_garamond_lacks_is_drawn_in_inter() {
    let modifier_letter_glottal_stop = "a\u{2c0}a";
    let paragraph = lay_out(modifier_letter_glottal_stop, TextStyle::PLAIN, GARAMOND);

    let files: Vec<usize> = font_files_and_weights(&paragraph)
        .into_iter()
        .map(|(bytes, _)| bytes)
        .collect();
    assert_eq!(
        files,
        [
            UPRIGHT_FILE_BYTES,
            INTER_LATIN_EXT_FILE_BYTES,
            UPRIGHT_FILE_BYTES
        ]
    );
}

#[test]
fn paragraphs_of_both_families_are_laid_out_with_the_same_fonts() {
    let mut fonts = Fonts::bundled();
    let widths_and_files = [BODY, GARAMOND, BODY].map(|style| {
        let paragraph = fonts.lay_out_paragraph(Paragraph::plain("Notebook", style), 360);
        (paragraph.width(), font_files_and_weights(&paragraph)[0].0)
    });

    assert_eq!(
        widths_and_files,
        [
            (78.434_08, INTER_LATIN_FILE_BYTES),
            (67.150_01, UPRIGHT_FILE_BYTES),
            (78.434_08, INTER_LATIN_FILE_BYTES)
        ]
    );
}

#[test]
fn eb_garamond_is_among_the_fonts_only_once_a_paragraph_asks_for_it() {
    let mut fonts = Fonts::bundled();
    let _ = fonts.lay_out_paragraph(Paragraph::plain("Note", BODY), 360);
    assert_eq!(fonts.font_data().len(), 4);

    for _ in 0..2 {
        let _ = fonts.lay_out_paragraph(Paragraph::plain("Note", GARAMOND), 360);
        assert_eq!(fonts.font_data().len(), 6);
    }
}

#[test]
fn the_digit_zero_of_eb_garamond_is_as_wide_as_it_draws_it() {
    let mut fonts = Fonts::bundled();
    let widths = [BODY, GARAMOND].map(|style| fonts.digit_zero_width(style));

    assert_eq!(widths, [10.724_609, 8.160_001]);
}
