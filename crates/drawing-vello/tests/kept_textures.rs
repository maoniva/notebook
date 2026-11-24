use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize};
use drawing_vello::measuring::{take_drawn_parts, wait_for_graphics_card};
use drawing_vello::{PreparationSettings, RendererPreparation};
use geometry::{Point, Rect, Scale, Size};

const SIZE: FrameSize = FrameSize {
    width: 64,
    height: 32,
};

fn page_filled_with(colour: Colour) -> DisplayList {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::default(), Size::new(64.0, 32.0)),
        colour,
    });
    display_list
}

fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(SIZE.width) + x) * 4;
    [
        pixels[start],
        pixels[start + 1],
        pixels[start + 2],
        pixels[start + 3],
    ]
}

#[test]
fn kept_textures_are_composed_at_their_offsets_with_each_part_timed() {
    let mut renderer = RendererPreparation::start_with(PreparationSettings::default())
        .finish()
        .unwrap();
    let red = renderer
        .draw_into_kept_texture(
            &page_filled_with(Colour::opaque(255, 0, 0)),
            Scale(1.0),
            SIZE,
        )
        .unwrap();
    let blue = renderer
        .draw_into_kept_texture(
            &page_filled_with(Colour::opaque(0, 0, 255)),
            Scale(1.0),
            SIZE,
        )
        .unwrap();
    let mut surface = renderer.off_screen_surface(SIZE);
    let _ = take_drawn_parts();

    renderer
        .compose_kept_textures(&[(&red, -44.0), (&blue, 20.0)], &mut surface)
        .unwrap();

    let image = surface.read_last_frame().unwrap();
    let pixels = image.premultiplied_rgba();
    assert_eq!(pixel(pixels, 10, 16), [255, 0, 0, 255]);
    assert_eq!(pixel(pixels, 30, 16), [0, 0, 255, 255]);
    assert_eq!(pixel(pixels, 60, 3), [0, 0, 255, 255]);
    let parts = take_drawn_parts();
    assert_eq!(parts.len(), 1);
    assert!(parts[0].waited_for_graphics_card.is_none());

    wait_for_graphics_card(true);
    renderer
        .draw_frame(&page_filled_with(Colour::WHITE), Scale(1.0), &mut surface)
        .unwrap();
    wait_for_graphics_card(false);
    let parts = take_drawn_parts();
    assert_eq!(parts.len(), 1);
    assert!(parts[0].waited_for_graphics_card.is_some());
}

#[test]
fn kept_textures_composed_by_the_plain_pass_land_where_the_renderer_composes_them() {
    let mut renderer = RendererPreparation::start_with(PreparationSettings::default())
        .finish()
        .unwrap();
    let red = renderer
        .draw_into_kept_texture(
            &page_filled_with(Colour::opaque(255, 0, 0)),
            Scale(1.0),
            SIZE,
        )
        .unwrap();
    let blue = renderer
        .draw_into_kept_texture(
            &page_filled_with(Colour::opaque(0, 0, 255)),
            Scale(1.0),
            SIZE,
        )
        .unwrap();
    let mut surface = renderer.off_screen_surface(SIZE);
    let mut composing = renderer.plain_composing();
    let _ = take_drawn_parts();

    for _ in 0..2 {
        renderer
            .compose_kept_textures_plainly(
                &mut composing,
                &[(&red, -44.0), (&blue, 20.0)],
                &mut surface,
            )
            .unwrap();
    }

    let image = surface.read_last_frame().unwrap();
    let pixels = image.premultiplied_rgba();
    assert_eq!(pixel(pixels, 10, 16), [255, 0, 0, 255]);
    assert_eq!(pixel(pixels, 19, 31), [255, 0, 0, 255]);
    assert_eq!(pixel(pixels, 20, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(pixels, 63, 31), [0, 0, 255, 255]);
    assert_eq!(take_drawn_parts().len(), 2);
}
