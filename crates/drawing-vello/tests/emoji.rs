use std::path::Path;

use drawing::{Colour, DisplayItem, DisplayList};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Size};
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
