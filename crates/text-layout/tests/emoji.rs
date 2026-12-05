use std::path::Path;

use drawing::{Colour, DisplayItem, DisplayList, GlyphRun};
use geometry::{Point, Rect, Size};
use text_layout::{
    CaretOffset, EmojiSizing, Fonts, LineLayout, Paragraph, ParagraphLayout, ParagraphStyle,
    TextColours,
};

use crate::paragraph::BODY;

pub const TEST_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

const SPREAD: &str =
    "a😀b👨\u{200d}👩\u{200d}👧\u{200d}👦c🇧🇷d1\u{fe0f}\u{20e3}e\u{2764}\u{fe0f}f👍🏽g";

const WIDE: u16 = 600;

fn with_emoji_font() -> Fonts {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::TextSize);
    fonts
}

fn spread() -> ParagraphLayout {
    with_emoji_font().lay_out_paragraph(Paragraph::plain(SPREAD, BODY), WIDE)
}

#[test]
fn each_emoji_is_one_character_for_moving_the_caret() {
    let paragraph = spread();
    let forwards: Vec<usize> =
        std::iter::successors(Some(0), |&offset| paragraph.character_after(offset)).collect();
    assert_eq!(
        forwards,
        [0, 1, 5, 6, 31, 32, 40, 41, 48, 49, 55, 56, 64, 65]
    );
    let backwards: Vec<usize> =
        std::iter::successors(Some(65), |&offset| paragraph.character_before(offset)).collect();
    assert_eq!(
        backwards,
        [65, 64, 56, 55, 49, 48, 41, 40, 32, 31, 6, 5, 1, 0]
    );
}

#[test]
fn the_caret_sits_on_either_side_of_an_emoji_and_never_inside_it() {
    let paragraph = spread();
    let x_at = |offset| paragraph.caret_place(CaretOffset::after(offset)).x;
    assert_eq!(
        [x_at(6), x_at(31), x_at(32), x_at(40)],
        [41.122_07, 62.289_063, 72.000_98, 93.167_97]
    );
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(20)),
        paragraph.caret_place(CaretOffset::after(6))
    );
}

#[test]
fn a_point_on_an_emoji_hits_the_nearer_side_of_the_whole_emoji() {
    let paragraph = spread();
    let x_of = |offset| paragraph.caret_place(CaretOffset::after(offset)).x;
    let family_left = x_of(6);
    let family_right = x_of(31);
    assert_eq!(
        paragraph.text_offset_at(Point::new(family_left + 2.0, 10.0)),
        CaretOffset::after(6)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(family_right - 2.0, 10.0)),
        CaretOffset::after(31)
    );
}

#[test]
fn a_selection_of_an_emoji_covers_the_whole_emoji() {
    let paragraph = spread();
    assert_eq!(
        paragraph.selection_rects(6..31, None, f32::from(WIDE)),
        [Rect::new(
            Point::new(41.122_07, 0.0),
            Size::new(21.166_992, 26.0)
        )]
    );
}

#[test]
fn an_emoji_keeps_the_line_height_and_baseline_of_text_without_one() {
    assert_eq!(
        spread().lines(),
        [LineLayout {
            text_range: 0..65,
            top: 0,
            height: 26,
            baseline: 19.0
        }]
    );
}

#[test]
fn an_emoji_font_changes_the_layout_fingerprint() {
    assert_eq!(
        with_emoji_font().layout_fingerprint(),
        [82, 55, 225, 188, 178, 49, 255, 110]
    );
}

#[test]
fn an_emoji_font_that_cannot_be_opened_leaves_the_bundled_fonts() {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(
        Path::new("/var/tmp/notebook-rust/no-such-font.ttf"),
        EmojiSizing::TextSize,
    );
    assert_eq!(
        fonts.layout_fingerprint(),
        Fonts::bundled().layout_fingerprint()
    );
}

fn sized_as_core_text(text: &str, style: ParagraphStyle) -> ParagraphLayout {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::CoreText);
    fonts.lay_out_paragraph(Paragraph::plain(text, style), WIDE)
}

fn emoji_glyph_run(paragraph: &ParagraphLayout) -> GlyphRun {
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    display_list
        .items()
        .iter()
        .find_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) if glyph_run.font.table(*b"CBDT").is_some() => {
                Some(glyph_run.clone())
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn core_text_sizing_sets_an_emoji_beside_small_text_larger_and_a_whole_number_of_pixels_wide() {
    let paragraph = sized_as_core_text("a😀b", BODY);
    let x_at = |offset| paragraph.caret_place(CaretOffset::after(offset)).x;
    assert_eq!(x_at(5) - x_at(1), 26.0);
    let glyph_run = emoji_glyph_run(&paragraph);
    assert_eq!(glyph_run.font_size, 20.5);
    assert_eq!(
        glyph_run.glyphs[0].place,
        Point::new(x_at(1) + 0.172_168, 19.0 + 1.312_5)
    );
}

#[test]
fn core_text_sizing_sets_an_emoji_beside_large_text_at_the_text_size() {
    let large = ParagraphStyle {
        font_size: 26,
        line_height: 34,
        ..BODY
    };
    let paragraph = sized_as_core_text("a😀b", large);
    let x_at = |offset| paragraph.caret_place(CaretOffset::after(offset)).x;
    assert_eq!(x_at(5) - x_at(1), 33.0);
    let glyph_run = emoji_glyph_run(&paragraph);
    assert_eq!(glyph_run.font_size, 26.0);
    assert_eq!(glyph_run.glyphs[0].place.y, 26.0);
}

#[test]
fn core_text_sizing_keeps_a_line_with_an_emoji_at_its_height_and_baseline() {
    assert_eq!(
        sized_as_core_text(SPREAD, BODY).lines(),
        [LineLayout {
            text_range: 0..65,
            top: 0,
            height: 26,
            baseline: 19.0
        }]
    );
}

#[test]
fn how_the_emoji_font_is_sized_changes_the_layout_fingerprint() {
    let mut core_text = Fonts::bundled();
    core_text.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::CoreText);
    assert_ne!(
        core_text.layout_fingerprint(),
        with_emoji_font().layout_fingerprint()
    );
}

fn draws_from_the_emoji_font(text: &str) -> Vec<bool> {
    let paragraph = with_emoji_font().lay_out_paragraph(Paragraph::plain(text, BODY), WIDE);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => Some(glyph_run.font.table(*b"CBDT").is_some()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_character_the_bundled_fonts_cover_is_an_emoji_when_the_emoji_variation_selector_follows_it() {
    assert_eq!(
        draws_from_the_emoji_font("a©\u{fe0f}b"),
        [false, true, false]
    );
    assert_eq!(draws_from_the_emoji_font("a©b"), [false]);
}

#[test]
fn a_glyph_run_of_the_emoji_font_names_its_file_and_one_of_a_bundled_font_names_none() {
    let paragraph = with_emoji_font().lay_out_paragraph(Paragraph::plain("a😀b", BODY), WIDE);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );

    let files: Vec<Option<&Path>> = display_list
        .items()
        .iter()
        .filter_map(|item| match item {
            DisplayItem::GlyphRun(glyph_run) => Some(glyph_run.font.file()),
            _ => None,
        })
        .collect();

    assert_eq!(files, [None, Some(Path::new(TEST_EMOJI_FONT)), None]);
}

#[test]
fn the_fonts_drawn_with_are_the_four_bundled_and_the_emoji_font_once_added() {
    let mut fonts = Fonts::bundled();
    let file_lengths = |fonts: &Fonts| -> Vec<usize> {
        fonts
            .font_data()
            .iter()
            .map(|font| font.bytes().len())
            .collect()
    };
    assert_eq!(file_lengths(&fonts), [127_304, 132_056, 268_772, 280_340]);

    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::TextSize);

    assert_eq!(
        file_lengths(&fonts),
        [127_304, 132_056, 268_772, 280_340, 95_444]
    );
}
