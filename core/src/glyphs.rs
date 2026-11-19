use std::collections::HashMap;

use parley::PositionedLayoutItem;
use skrifa::MetadataProvider;
use skrifa::bitmap::BitmapFormat;
use vello::Scene;
use vello::kurbo::Affine;
use vello::peniko::{Color, Fill, FontData};

use crate::layout::TextLayout;

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Outlines,
    CoreText { postscript: String, tinted: bool },
}

#[derive(Default)]
pub struct Glyphs {
    kinds: HashMap<(u64, u32), Kind>,
    #[cfg(target_vendor = "apple")]
    atlas: crate::emoji::CoreTextAtlas,
}

fn kind_of(font: &FontData) -> Kind {
    let Ok(font) = skrifa::FontRef::from_index(font.data.as_ref(), font.index) else {
        return Kind::Outlines;
    };
    let has = |tag: &[u8; 4]| font.table_data(skrifa::Tag::new(tag)).is_some();
    let postscript = || {
        font.localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
            .english_or_first()
            .map(|name| name.chars().collect::<String>())
            .unwrap_or_default()
    };
    match () {
        _ if font.bitmap_strikes().format() == Some(BitmapFormat::Sbix) => Kind::CoreText {
            postscript: postscript(),
            tinted: false,
        },
        _ if (has(&crate::cascade::HIDDEN_OUTLINES) || has(&crate::cascade::RENAMED_OUTLINES)) && !has(b"glyf") && !has(b"CFF ") && !has(b"CFF2") => Kind::CoreText {
            postscript: postscript(),
            tinted: true,
        },
        _ => Kind::Outlines,
    }
}

impl Glyphs {
    pub fn draw(&mut self, scene: &mut Scene, layout: &TextLayout, color: Color, hint: bool, shift: Affine) {
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let run = glyph_run.run();
                let glyphs = glyph_run.positioned_glyphs().map(|glyph| vello::Glyph {
                    id: glyph.id,
                    x: glyph.x,
                    y: glyph.y,
                });
                let font = run.font();
                let kind = self.kinds.entry((font.data.id(), font.index)).or_insert_with(|| kind_of(font)).clone();
                if let Kind::CoreText { postscript, tinted } = kind {
                    let tint = tinted.then(|| color.to_rgba8().to_u8_array());
                    if self.draw_sprites(scene, (font.data.id(), &postscript), run.font_size(), tint, glyphs.clone(), shift) {
                        continue;
                    }
                }
                scene
                    .draw_glyphs(run.font())
                    .brush(color)
                    .hint(hint)
                    .transform(shift)
                    .font_size(run.font_size())
                    .normalized_coords(bytemuck::cast_slice(run.normalized_coords()))
                    .draw(Fill::NonZero, glyphs);
            }
        }
    }

    #[cfg(target_vendor = "apple")]
    fn draw_sprites(
        &mut self,
        scene: &mut Scene,
        font: (u64, &str),
        size: f32,
        tint: Option<[u8; 4]>,
        glyphs: impl Iterator<Item = vello::Glyph>,
        shift: Affine,
    ) -> bool {
        for glyph in glyphs {
            let key = crate::emoji::SpriteKey {
                font: font.0,
                glyph: glyph.id,
                size: size.to_bits(),
                color: tint,
            };
            let Some(sprite) = self.atlas.sprite(key, font.1) else {
                continue;
            };
            let x = (f64::from(glyph.x) + sprite.left).round();
            let y = (f64::from(glyph.y) + sprite.top).round();
            scene.draw_image(&sprite.image, shift * Affine::translate((x, y)));
        }
        true
    }

    #[cfg(not(target_vendor = "apple"))]
    fn draw_sprites(&mut self, _: &mut Scene, _: (u64, &str), _: f32, _: Option<[u8; 4]>, _: impl Iterator<Item = vello::Glyph>, _: Affine) -> bool {
        false
    }
}
