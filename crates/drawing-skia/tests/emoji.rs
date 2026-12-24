use std::path::Path;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{
    EmojiSizing, FontFamily, Fonts, Paragraph, ParagraphStyle, StyledRange, TextColours, TextStyle,
};

use crate::drawn::{drawn, pixel};
use crate::stored_image::assert_matches_stored_image;

pub const TEST_EMOJI_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/fonts/test/NotoColorEmoji-Subset.ttf"
);

const SPREAD: &str = "Faces 😀 👍🏽 family 👨\u{200d}👩\u{200d}👧\u{200d}👦 flag 🇧🇷 keycap 1\u{fe0f}\u{20e3} \
                      heart \u{2764} \u{2764}\u{fe0f}";

pub const BODY: ParagraphStyle = ParagraphStyle {
    family: FontFamily::Inter,
    font_size: 17,
    line_height: 26,
    weight: 400,
    bold_weight: 700,
};

const WIDTH: u16 = 480;

pub fn fonts_with_emoji() -> Fonts {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(TEST_EMOJI_FONT), EmojiSizing::TextSize);
    fonts
}

pub fn emoji_lines(top: f32, ink: Colour, paper: Colour) -> DisplayList {
    let mut fonts = fonts_with_emoji();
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
                first_line_indent: 0,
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

pub fn emoji_in_both_appearances() -> DisplayList {
    let mut display_list = emoji_lines(0.0, Colour::opaque(30, 30, 40), Colour::WHITE);
    for item in emoji_lines(
        64.0,
        Colour::opaque(230, 230, 225),
        Colour::opaque(28, 28, 30),
    )
    .into_items()
    {
        display_list.push(item);
    }
    display_list
}

#[test]
fn emoji_draw_in_colour_whatever_the_ink_and_style_of_their_text() {
    assert_matches_stored_image(&drawn(&emoji_in_both_appearances(), 520, 128), "emoji");
}

fn is_colour(pixel: [u8; 4]) -> bool {
    let [red, green, blue, _] = pixel;
    red.abs_diff(green)
        .max(green.abs_diff(blue))
        .max(red.abs_diff(blue))
        > 40
}

#[test]
fn a_noto_color_emoji_glyph_draws_colour_pixels_inside_the_rectangle_layout_gives_it() {
    let text = "a 😀 b";
    let emoji = 2..6;
    let margin = 20.0;
    let paragraph = fonts_with_emoji().lay_out_paragraph(Paragraph::plain(text, BODY), 100);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::new(margin, margin),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    let image = drawn(&display_list, 140, 66);
    let [laid_out_rect] = paragraph.selection_rects(emoji, None, 100.0)[..] else {
        panic!("the emoji lies on one line");
    };
    let emoji_rect = Rect::new(
        Point::new(
            laid_out_rect.origin.x + margin,
            laid_out_rect.origin.y + margin,
        ),
        laid_out_rect.size,
    );
    let mut colour_inside = 0;
    for y in 0..image.height() {
        for x in 0..image.width() {
            if !is_colour(pixel(&image, usize::from(x), usize::from(y))) {
                continue;
            }
            assert!(
                emoji_rect.contains(Point::new(f32::from(x) + 0.5, f32::from(y) + 0.5)),
                "a colour pixel at ({x}, {y}) lies outside {emoji_rect:?}"
            );
            colour_inside += 1;
        }
    }
    assert!(colour_inside > 100, "only {colour_inside} colour pixels");
}
