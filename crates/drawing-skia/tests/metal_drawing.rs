use std::path::Path;

use drawing::{Colour, DisplayItem, DisplayList, FrameRenderer, FrameSize};
use drawing_skia::{GraphicsCardRenderer, Image, MetalTexture, RendererPreparation};
use geometry::{Point, Rect, Scale, Size};
use objc2_metal::{
    MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureUsage,
};
use text_layout::{EmojiSizing, Fonts, Paragraph, ParagraphStyle, TextColours};

const APPLE_COLOR_EMOJI: &str = "/System/Library/Fonts/Apple Color Emoji.ttc";
const SIZE: FrameSize = FrameSize {
    width: 40,
    height: 20,
};

fn renderer() -> GraphicsCardRenderer {
    RendererPreparation::start()
        .finish()
        .expect("the Mac's graphics card draws")
}

fn off_screen_texture(renderer: &GraphicsCardRenderer) -> MetalTexture {
    // SAFETY: the texture is 40 by 20 pixels, far within the largest 2D texture of every Metal device, 8192 pixels
    // on the oldest, in a pixel format every device can draw onto.
    let descriptor = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::BGRA8Unorm,
            usize::from(SIZE.width),
            usize::from(SIZE.height),
            false,
        )
    };
    descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
    descriptor.setStorageMode(MTLStorageMode::Private);
    let texture = renderer
        .device()
        .newTextureWithDescriptor(&descriptor)
        .expect("the graphics card makes a texture");
    let mut texture = MetalTexture::new(texture);
    texture.keep_readable(true);
    texture
}

fn drawn(renderer: &mut GraphicsCardRenderer, display_list: &DisplayList, scale: f32) -> Image {
    let mut texture = off_screen_texture(renderer);
    renderer
        .draw_frame(display_list, Scale(scale), &mut texture)
        .expect("the frame is drawn");
    texture
        .drawn_image()
        .cloned()
        .expect("the frame is read back")
}

fn pixel(image: &Image, x: usize, y: usize) -> [u8; 4] {
    let start = (y * usize::from(image.width()) + x) * 4;
    image.premultiplied_rgba()[start..start + 4]
        .try_into()
        .unwrap()
}

#[test]
fn a_frame_on_metal_fills_its_rectangles_at_the_scale_and_leaves_the_rest_clear() {
    let mut display_list = DisplayList::new();
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 5.0)),
        colour: Colour::opaque(200, 0, 0),
    });

    let image = drawn(&mut renderer(), &display_list, 2.0);

    assert_eq!((image.width(), image.height()), (40, 20));
    assert_eq!(pixel(&image, 0, 0), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 19, 9), [200, 0, 0, 255]);
    assert_eq!(pixel(&image, 20, 9), [0, 0, 0, 0]);
    assert_eq!(pixel(&image, 0, 10), [0, 0, 0, 0]);
}

#[test]
fn a_frame_drawn_onto_a_texture_not_kept_readable_gives_no_image() {
    let mut renderer = renderer();
    let mut texture = off_screen_texture(&renderer);
    texture.keep_readable(false);

    renderer
        .draw_frame(&DisplayList::new(), Scale(1.0), &mut texture)
        .unwrap();

    assert!(texture.drawn_image().is_none());
}

#[test]
fn apple_color_emoji_is_drawn_in_colour_by_core_text_from_its_file() {
    let mut fonts = Fonts::bundled();
    fonts.add_emoji_font(Path::new(APPLE_COLOR_EMOJI), EmojiSizing::CoreText);
    let style = ParagraphStyle {
        font_size: 14,
        line_height: 18,
        weight: 400,
        bold_weight: 700,
    };
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain("😀", style), 40);
    let mut display_list = DisplayList::new();
    paragraph.draw(
        Point::default(),
        TextColours {
            ink: Colour::BLACK,
            highlight: Colour::WHITE,
        },
        &mut display_list,
    );

    let image = drawn(&mut renderer(), &display_list, 2.0);

    let yellow = image
        .premultiplied_rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|[red, green, blue, alpha]| {
            *alpha == 255 && *red > 200 && *green > 150 && *blue < 100
        })
        .count();
    assert!(yellow > 100, "{yellow} yellow pixels");
}
