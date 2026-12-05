use std::path::Path;

use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer};
use drawing_vello::{Image, ImageSize, ProcessorRenderer};
use geometry::{Point, Rect, Scale, Size};
use text_layout::{
    EmojiSizing, Fonts, Paragraph, ParagraphStyle, StyledRange, TextColours, TextStyle,
};

use crate::stored_image::assert_matches_stored_image;

pub const TEST_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

pub const SPREAD: &str = "Faces 😀 👍🏽 family 👨\u{200d}👩\u{200d}👧\u{200d}👦 flag 🇧🇷 keycap 1\u{fe0f}\u{20e3} \
                          heart \u{2764} \u{2764}\u{fe0f}";

const BODY: ParagraphStyle = ParagraphStyle {
    font_size: 17,
    line_height: 26,
    weight: 400,
    bold_weight: 700,
};

const WIDTH: u16 = 480;

pub fn emoji_lines(top: f32, ink: Colour, paper: Colour) -> DisplayList {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::TextSize);
    let styled_ranges = [
        StyledRange {
            range: 0..19,
            style: TextStyle::BOLD,
        },
        StyledRange {
            range: 20..53,
            style: TextStyle::ITALIC.with(TextStyle::HIGHLIGHT),
        },
        StyledRange {
            range: 53..67,
            style: TextStyle::UNDERLINE,
        },
    ];
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, top),
            Size::new(f32::from(WIDTH) + 40.0, 64.0),
        ),
        colour: paper,
    });
    for (line_top, styled_ranges) in [(6.0, &[][..]), (32.0, &styled_ranges[..])] {
        let paragraph = fonts.lay_out_paragraph(
            Paragraph {
                text: SPREAD,
                styled_ranges,
                style: BODY,
            },
            WIDTH,
        );
        paragraph.draw(
            Point::new(20.0, top + line_top),
            TextColours {
                ink,
                highlight: Colour::opaque(255, 226, 120),
            },
            &mut display_list,
        );
    }
    display_list
}

#[test]
fn emoji_draw_in_colour_whatever_the_ink_and_style_of_their_text() {
    let mut display_list = emoji_lines(0.0, Colour::opaque(30, 30, 40), Colour::WHITE);
    for item in emoji_lines(
        64.0,
        Colour::opaque(230, 230, 225),
        Colour::opaque(28, 28, 30),
    )
    .items()
    {
        display_list.push(item.clone());
    }
    let image = ProcessorRenderer::new().draw(&display_list, 520, 128);
    assert_matches_stored_image(image, "emoji");
}

const SBIX_TEST_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Sbix.ttf"
);

fn drawn_alone(text: &str, font_size: u16, scale: u16) -> Vec<[u8; 4]> {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(SBIX_TEST_FONT), EmojiSizing::TextSize);
    let paragraph = fonts.lay_out_paragraph(
        Paragraph::plain(
            text,
            ParagraphStyle {
                font_size,
                line_height: font_size * 2,
                weight: 400,
                bold_weight: 700,
            },
        ),
        WIDTH,
    );
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    let side = font_size * 2 * scale;
    let mut image = Image::blank(ImageSize {
        width: side,
        height: side,
    });
    let Ok(()) =
        ProcessorRenderer::new().draw_frame(&display_list, Scale(f32::from(scale)), &mut image);
    image.premultiplied_rgba().as_chunks::<4>().0.to_vec()
}

fn left_square_mirrored(pixels: &[[u8; 4]], side: usize, square: usize) -> Vec<[u8; 4]> {
    pixels
        .chunks(side)
        .flat_map(|row| row[..square].iter().rev().copied())
        .collect()
}

fn left_square(pixels: &[[u8; 4]], side: usize, square: usize) -> Vec<[u8; 4]> {
    pixels
        .chunks(side)
        .flat_map(|row| row[..square].iter().copied())
        .collect()
}

fn is_blank(pixels: &[[u8; 4]]) -> bool {
    pixels.iter().all(|pixel| pixel[3] == 0)
}

#[test]
fn an_emoji_picture_in_apples_emjc_format_draws_as_the_same_picture_in_png() {
    let png = drawn_alone("👍", 17, 2);
    assert!(!is_blank(&png));
    assert_eq!(drawn_alone("👧", 17, 2), png);
}

#[test]
fn an_emoji_picture_that_names_another_draws_as_that_one_or_its_mirror() {
    let picture = drawn_alone("👍", 20, 1);
    assert_eq!(drawn_alone("👦", 20, 1), picture);
    let flipped = drawn_alone("👩", 20, 1);
    assert!(!is_blank(&flipped));
    assert_eq!(
        left_square_mirrored(&flipped, 40, 20),
        left_square(&picture, 40, 20)
    );
}

#[test]
fn an_emoji_missing_from_the_nearest_picture_size_draws_from_another_size() {
    assert!(!is_blank(&drawn_alone("😀", 34, 1)));
}

#[cfg(feature = "vulkan")]
pub fn sbix_line(top: f32) -> DisplayList {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(SBIX_TEST_FONT), EmojiSizing::CoreText);
    let paragraph =
        fonts.lay_out_paragraph(Paragraph::plain("Pictures 👍 👧 👦 👩 😀", BODY), WIDTH);
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, top),
            Size::new(f32::from(WIDTH) + 40.0, 40.0),
        ),
        colour: Colour::WHITE,
    });
    paragraph.draw(
        Point::new(20.0, top + 6.0),
        TextColours {
            ink: Colour::opaque(30, 30, 40),
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    display_list
}
