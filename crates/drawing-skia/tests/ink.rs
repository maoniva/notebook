use drawing::{Colour, DisplayList};
use geometry::{Point, Rect};
use text_layout::{Paragraph, TextColours};

use crate::drawn::{drawn, pixel};
use crate::emoji::{BODY, fonts_with_emoji};

const LINE_WIDTH: u16 = 400;
const MARGIN: u16 = 20;
const WIDTH: u16 = LINE_WIDTH + 2 * MARGIN;
const HEIGHT: u16 = 26 + 2 * MARGIN;

fn character_rects(text: &str) -> (DisplayList, Vec<Rect>) {
    let paragraph = fonts_with_emoji().lay_out_paragraph(Paragraph::plain(text, BODY), LINE_WIDTH);
    let margin = f32::from(MARGIN);
    assert_eq!(paragraph.lines().len(), 1);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::new(margin, margin),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    let rects = text
        .char_indices()
        .flat_map(|(start, character)| {
            paragraph.selection_rects(
                start..start + character.len_utf8(),
                None,
                f32::from(LINE_WIDTH),
            )
        })
        .map(|rect| {
            Rect::new(
                Point::new(rect.origin.x + margin, rect.origin.y + margin),
                rect.size,
            )
        })
        .collect();
    (display_list, rects)
}

fn overlaps(rect: &Rect, x: u16, y: u16) -> bool {
    let (left, top) = (f32::from(x), f32::from(y));
    left < rect.origin.x + rect.size.width
        && left + 1.0 > rect.origin.x
        && top < rect.origin.y + rect.size.height
        && top + 1.0 > rect.origin.y
}

fn assert_ink_inside_character_rects(text: &str) {
    let (display_list, rects) = character_rects(text);
    let image = drawn(&display_list, WIDTH, HEIGHT);
    let mut inked = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            if pixel(&image, usize::from(x), usize::from(y))[3] == 0 {
                continue;
            }
            inked += 1;
            assert!(
                rects.iter().any(|rect| overlaps(rect, x, y)),
                "ink at ({x}, {y}) lies outside every rectangle layout reports for the characters of {text:?}"
            );
        }
    }
    assert!(inked > 200, "only {inked} pixels inked");
}

#[test]
fn the_ink_of_a_line_of_body_text_lies_inside_the_rectangles_layout_reports_for_its_glyphs() {
    assert_ink_inside_character_rects("Notebook keeps every note in one scroll.");
}

#[test]
fn the_ink_of_a_line_with_a_colour_emoji_lies_inside_the_rectangles_layout_reports_for_its_glyphs()
{
    assert_ink_inside_character_rects("Notes 😀 and 👍🏽 too");
}
