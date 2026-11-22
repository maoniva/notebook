use std::path::Path;

use geometry::{Point, Rect, Size};
use text_layout::{CaretOffset, Fonts, LineLayout, Paragraph, ParagraphLayout};

use crate::paragraph::BODY;

pub const TEST_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

const SPREAD: &str = "a😀b👨\u{200d}👩\u{200d}👧\u{200d}👦c🇧🇷d1\u{fe0f}\u{20e3}e\u{2764}\u{fe0f}f👍🏽g";

const WIDE: u16 = 600;

fn with_emoji_font() -> Fonts {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT));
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
    assert_eq!(forwards, [0, 1, 5, 6, 31, 32, 40, 41, 48, 49, 55, 56, 64, 65]);
    let backwards: Vec<usize> =
        std::iter::successors(Some(65), |&offset| paragraph.character_before(offset)).collect();
    assert_eq!(backwards, [65, 64, 56, 55, 49, 48, 41, 40, 32, 31, 6, 5, 1, 0]);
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
        [138, 124, 99, 226, 173, 103, 218, 112]
    );
}

#[test]
fn an_emoji_font_that_cannot_be_opened_leaves_the_bundled_fonts() {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new("/var/tmp/notebook-rust/no-such-font.ttf"));
    assert_eq!(
        fonts.layout_fingerprint(),
        Fonts::bundled().layout_fingerprint()
    );
}
