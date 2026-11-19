use drawing::{Colour, DisplayItem, DisplayList};
use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Size};
use text_layout::{Fonts, Paragraph, ParagraphStyle, TextColours};

use crate::stored_image::assert_matches_stored_image;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

#[test]
fn a_paragraph_draws_as_the_stored_image() {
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
        rect: Rect::new(Point::default(), Size::new(400.0, 128.0)),
        colour: Colour::WHITE,
    });
    paragraph.draw(
        Point::new(20.0, 12.0),
        TextColours {
            ink: Colour::opaque(30, 30, 40),
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    let image = ProcessorRenderer::new(0).draw(&display_list, 400, 128);
    assert_matches_stored_image(image, "paragraph");
}
