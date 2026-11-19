use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;

use objc2_core_foundation::{CFRetained, CGPoint, CGRect};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_core_text::{CTFont, CTFontOrientation};
use vello::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};

const PADDING: f64 = 1.0;

#[derive(Clone)]
pub struct Sprite {
    pub image: ImageBrush,
    pub left: f64,
    pub top: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpriteKey {
    pub font: u64,
    pub glyph: u32,
    pub size: u32,
    pub color: Option<[u8; 4]>,
}

#[derive(Default)]
pub struct CoreTextAtlas {
    fonts: HashMap<(u64, u32), CFRetained<CTFont>>,
    sprites: HashMap<SpriteKey, Option<Sprite>>,
}

impl CoreTextAtlas {
    pub fn sprite(&mut self, key: SpriteKey, postscript: &str) -> Option<Sprite> {
        if let Some(sprite) = self.sprites.get(&key) {
            return sprite.clone();
        }
        let font = self
            .fonts
            .entry((key.font, key.size))
            .or_insert_with(|| crate::cascade_apple::font_named(postscript, f64::from(f32::from_bits(key.size))))
            .clone();
        let sprite = rasterize(&font, key.glyph as u16, key.color);
        self.sprites.insert(key, sprite.clone());
        sprite
    }
}

fn fill(context: &CGContext, color: Option<[u8; 4]>) {
    if let Some([red, green, blue, alpha]) = color {
        let channel = |value: u8| f64::from(value) / 255.0;
        CGContext::set_rgb_fill_color(Some(context), channel(red), channel(green), channel(blue), channel(alpha));
    }
}

fn rasterize(font: &CTFont, glyph: u16, color: Option<[u8; 4]>) -> Option<Sprite> {
    let mut glyphs = [glyph];
    let mut bounds = CGRect::default();
    unsafe {
        font.bounding_rects_for_glyphs(
            CTFontOrientation::Default,
            NonNull::from(&mut glyphs[0]),
            &mut bounds,
            1,
        );
    }
    if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 {
        return None;
    }
    let origin_x = PADDING - bounds.origin.x.floor();
    let origin_y = PADDING - bounds.origin.y.floor();
    let width = (bounds.size.width.ceil() + 2.0 * PADDING + 1.0) as usize;
    let height = (bounds.size.height.ceil() + 2.0 * PADDING + 1.0) as usize;
    let mut pixels = vec![0u8; width * height * 4];
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0;
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            info,
        )
    }?;
    fill(&context, color);
    let mut position = CGPoint {
        x: origin_x,
        y: origin_y,
    };
    unsafe {
        font.draw_glyphs(
            NonNull::from(&mut glyphs[0]),
            NonNull::from(&mut position),
            1,
            &context,
        );
    }
    drop(context);
    unpremultiply(&mut pixels);
    let image = ImageData {
        data: Blob::new(Arc::new(pixels)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: width as u32,
        height: height as u32,
    };
    Some(Sprite {
        image: ImageBrush::new(image),
        left: -origin_x,
        top: origin_y - height as f64,
    })
}

fn unpremultiply(pixels: &mut [u8]) {
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}
