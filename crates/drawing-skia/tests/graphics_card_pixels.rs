use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Path, PathStep, RoundedRectShadow,
};
use drawing_skia::{CardChoice, Image, ImageSize, ProcessorRenderer, RendererPreparation};
use geometry::{Point, Rect, Scale, Scaling, Size};
use stored_images::{DrawnOn, compare_pixels};
use text_layout::{Paragraph, ParagraphStyle, TextColours};

use crate::emoji::{emoji_in_both_appearances, emoji_lines, fonts_with_emoji};
use crate::stored_image::assert_drawn_on_matches_stored_image;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";
const SIZE: FrameSize = FrameSize {
    width: 800,
    height: 296,
};

fn page_with_a_paragraph() -> DisplayList {
    let paragraph = fonts_with_emoji().lay_out_paragraph(
        Paragraph::plain(
            SAMPLE,
            ParagraphStyle {
                font_size: 13,
                line_height: 20,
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
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(20.5, 70.0), Size::new(120.0, 30.0)),
        corner_radius: 8.0,
        colour: Colour::opaque(200, 40, 40),
    });
    display_list.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: Rect::new(Point::new(160.0, 150.0), Size::new(180.0, 36.0)),
        corner_radius: 18.0,
        drop: 3.0,
        blur_deviation: 6.0,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 40,
        },
    }));
    paragraph.draw(
        Point::new(20.0, 12.0),
        TextColours {
            ink: Colour::opaque(30, 30, 40),
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );
    for item in emoji_lines(192.0, Colour::opaque(30, 30, 40), Colour::WHITE).into_items() {
        display_list.push(item);
    }
    display_list.push(toolbar_picture_in_a_clip());
    display_list.push(growing_bar());
    display_list
}

fn growing_bar() -> DisplayItem {
    let bar = Rect::new(Point::new(440.0, 150.0), Size::new(300.0, 50.0));
    let mut items = DisplayList::new();
    items.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
        rect: bar,
        corner_radius: 25.0,
        drop: 3.0,
        blur_deviation: 6.0,
        colour: Colour {
            red: 0,
            green: 0,
            blue: 0,
            alpha: 40,
        },
    }));
    items.push(DisplayItem::FillRoundedRect {
        rect: bar,
        corner_radius: 25.0,
        colour: Colour {
            red: 255,
            green: 254,
            blue: 252,
            alpha: 235,
        },
    });
    items.push(DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(460.0, 175.5)),
            PathStep::LineTo(Point::new(500.5, 175.5)),
        ]),
        width: 1.75,
        colour: Colour::opaque(55, 52, 44),
    });
    let mut scaled = DisplayList::new();
    scaled.push(DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(600.0, 200.0), 0.7139),
        items,
    });
    DisplayItem::Faded {
        opacity: 164,
        items: scaled,
    }
}

fn toolbar_picture_in_a_clip() -> DisplayItem {
    let ink = Colour::opaque(55, 52, 44);
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(150.0, 66.0), Size::new(120.0, 40.0)),
        colour: Colour {
            red: 55,
            green: 52,
            blue: 44,
            alpha: 33,
        },
    });
    clipped.push(DisplayItem::StrokePath {
        path: Path::new(vec![
            PathStep::MoveTo(Point::new(162.0, 80.5)),
            PathStep::LineTo(Point::new(176.5, 80.5)),
            PathStep::CubicTo(
                Point::new(186.0, 80.5),
                Point::new(186.0, 95.5),
                Point::new(176.5, 95.5),
            ),
            PathStep::LineTo(Point::new(169.0, 95.5)),
            PathStep::MoveTo(Point::new(168.0, 74.5)),
            PathStep::LineTo(Point::new(162.0, 80.5)),
            PathStep::LineTo(Point::new(168.0, 86.5)),
        ]),
        width: 1.1,
        colour: ink,
    });
    DisplayItem::Clip {
        rect: Rect::new(Point::new(155.0, 70.0), Size::new(100.0, 32.0)),
        corner_radius: 16.0,
        items: clipped,
    }
}

fn check_under_the_counted_pixel_rule(choice: CardChoice) {
    let display_list = page_with_a_paragraph();
    let mut graphics_card = RendererPreparation::start(choice, None).finish().unwrap();
    assert_eq!(
        graphics_card.card().is_software_driver,
        choice == CardChoice::SoftwareDriver
    );
    for scale in [Scale(1.0), Scale(2.0)] {
        let mut processor_image = Image::blank(ImageSize::from(SIZE));
        ProcessorRenderer::new()
            .draw_frame(&display_list, scale, &mut processor_image)
            .unwrap();
        let mut surface = graphics_card.off_screen_surface(SIZE);
        graphics_card
            .draw_frame(&display_list, scale, &mut surface)
            .unwrap();
        let graphics_card_image = surface.last_frame().unwrap();

        assert_eq!(
            (graphics_card_image.width(), graphics_card_image.height()),
            (SIZE.width, SIZE.height),
            "at scale {}, the frame read back from the graphics card is not the size it was drawn at",
            scale.0
        );
        let compared = compare_pixels(
            processor_image.premultiplied_rgba(),
            graphics_card_image.premultiplied_rgba(),
            DrawnOn::GraphicsCard,
        );
        println!(
            "{} at scale {}: {} pixels differ by more than the counted channel difference",
            graphics_card.card().name,
            scale.0,
            compared.differing
        );
        assert!(
            compared.alike,
            "at scale {}, the graphics card's frame is unlike the processor's under the counted pixel rule: {} \
             pixels differ",
            scale.0, compared.differing
        );
    }
}

#[test]
fn the_graphics_card_and_its_software_driver_draw_what_the_processor_draws_under_the_counted_pixel_rule()
 {
    check_under_the_counted_pixel_rule(CardChoice::GraphicsCard);
    check_under_the_counted_pixel_rule(CardChoice::SoftwareDriver);
}

#[test]
fn colour_emoji_drawn_by_freetype_on_the_graphics_card_and_its_software_driver_match_the_processor_s_stored_image()
 {
    for choice in [CardChoice::GraphicsCard, CardChoice::SoftwareDriver] {
        let mut graphics_card = RendererPreparation::start(choice, None).finish().unwrap();
        let mut surface = graphics_card.off_screen_surface(FrameSize {
            width: 520,
            height: 128,
        });
        graphics_card
            .draw_frame(&emoji_in_both_appearances(), Scale(1.0), &mut surface)
            .unwrap();
        let mut processor_image = Image::blank(ImageSize {
            width: 520,
            height: 128,
        });
        ProcessorRenderer::new()
            .draw_frame(
                &emoji_in_both_appearances(),
                Scale(1.0),
                &mut processor_image,
            )
            .unwrap();
        let graphics_card_image = surface.last_frame().unwrap();
        println!(
            "{}, emoji: {} pixels differ by more than the counted channel difference",
            graphics_card.card().name,
            compare_pixels(
                processor_image.premultiplied_rgba(),
                graphics_card_image.premultiplied_rgba(),
                DrawnOn::GraphicsCard
            )
            .differing
        );

        assert_drawn_on_matches_stored_image(&graphics_card_image, "emoji", DrawnOn::GraphicsCard);
    }
}

fn red_through_a_clip_from(left: f32, width: f32) -> DisplayList {
    let mut red = DisplayList::new();
    red.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 10.0)),
        colour: Colour::opaque(200, 0, 0),
    });
    let mut clipped = DisplayList::new();
    clipped.push(DisplayItem::Clip {
        rect: Rect::new(Point::new(left, 2.0), Size::new(width, 3.0)),
        corner_radius: 0.0,
        items: red,
    });
    clipped
}

fn alpha_at(image: &Image, x: usize, y: usize) -> u8 {
    image.premultiplied_rgba()[(y * usize::from(image.width()) + x) * 4 + 3]
}

#[test]
fn a_clip_with_square_corners_ending_on_a_pixel_centre_lets_that_pixel_through_on_the_graphics_card_as_on_the_processor()
 {
    let size = FrameSize {
        width: 40,
        height: 20,
    };
    let clipped = red_through_a_clip_from(10.25, 0.25);
    let mut processor_image = Image::blank(ImageSize::from(size));
    ProcessorRenderer::new()
        .draw_frame(&clipped, Scale(1.0), &mut processor_image)
        .unwrap();
    let mut graphics_card = RendererPreparation::start(CardChoice::SoftwareDriver, None)
        .finish()
        .unwrap();
    let mut surface = graphics_card.off_screen_surface(size);
    graphics_card
        .draw_frame(&clipped, Scale(1.0), &mut surface)
        .unwrap();
    let graphics_card_image = surface.last_frame().unwrap();

    assert_eq!(
        (
            alpha_at(&processor_image, 10, 3),
            alpha_at(&graphics_card_image, 10, 3)
        ),
        (255, 255)
    );
}
