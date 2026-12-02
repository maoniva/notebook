use drawing::{
    Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize, Path, PathStep, RoundedRectShadow,
};
use drawing_vello::{
    Image, ImageSize, PreparationSettings, ProcessorRenderer, RendererPreparation,
};
use geometry::{Point, Rect, Scale, Scaling, Size};
use stored_images::GRAPHICS_CARD_CHANNEL_DIFFERENCE;
use text_layout::{Fonts, Paragraph, ParagraphStyle, TextColours};

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";
const SIZE: FrameSize = FrameSize {
    width: 800,
    height: 296,
};
const NOTICEABLE_DIFFERENCE: u8 = 32;

struct Difference {
    largest: u8,
    noticeable_pixels: usize,
}

fn page_with_a_paragraph() -> DisplayList {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(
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
    for item in crate::emoji::emoji_lines(192.0, Colour::opaque(30, 30, 40), Colour::WHITE).items()
    {
        display_list.push(item.clone());
    }
    for item in crate::emoji::sbix_line(256.0).items() {
        display_list.push(item.clone());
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

fn difference(processor: &Image, graphics_card: &Image) -> Difference {
    let pixels = processor
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(graphics_card.premultiplied_rgba().as_chunks::<4>().0);
    let channel_differences = |(a, b): (&[u8; 4], &[u8; 4])| {
        a.iter()
            .zip(b)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0)
    };
    let per_pixel: Vec<u8> = pixels.map(channel_differences).collect();
    Difference {
        largest: per_pixel.iter().copied().max().unwrap_or(0),
        noticeable_pixels: per_pixel
            .iter()
            .filter(|difference| **difference > NOTICEABLE_DIFFERENCE)
            .count(),
    }
}

fn check_within_the_recorded_difference(settings: &PreparationSettings) {
    let display_list = page_with_a_paragraph();
    let mut graphics_card = RendererPreparation::start_with(settings.clone())
        .finish()
        .unwrap();
    assert_eq!(
        graphics_card.adapter().is_software_driver,
        settings.software_driver
    );
    for scale in [Scale(1.0), Scale(2.0)] {
        let mut processor_image = Image::blank(ImageSize::from(SIZE));
        let Ok(()) =
            ProcessorRenderer::new().draw_frame(&display_list, scale, &mut processor_image);
        let mut surface = graphics_card.off_screen_surface(SIZE);
        graphics_card
            .draw_frame(&display_list, scale, &mut surface)
            .unwrap();
        let graphics_card_image = surface.read_last_frame().unwrap();

        let difference = difference(&processor_image, &graphics_card_image);
        assert!(
            difference.largest <= GRAPHICS_CARD_CHANNEL_DIFFERENCE,
            "at scale {}, a channel differs by {}",
            scale.0,
            difference.largest
        );
        assert_eq!(difference.noticeable_pixels, 0);
    }
}

#[test]
fn the_graphics_card_draws_what_the_processor_draws_within_the_recorded_difference() {
    check_within_the_recorded_difference(&PreparationSettings::default());
}

#[cfg(feature = "vulkan")]
#[test]
fn the_software_driver_draws_what_the_processor_draws_within_the_recorded_difference() {
    check_within_the_recorded_difference(&PreparationSettings {
        software_driver: true,
        pipeline_cache_folder: None,
    });
}
