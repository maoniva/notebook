use parley::fontique::{
    Blob, Collection, CollectionOptions, GenericFamily, SourceCache, SourceId, SourceInfo,
    SourceKind,
};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight,
    LayoutContext, LineHeight, OverflowWrap, StyleProperty,
};

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use drawing::FontData;

use crate::moving::{lines_broken_inside_a_word, words_of};
use crate::paragraph::{Highlighted, ParagraphLayout};
use crate::style::{Paragraph, TextStyle};

const BUNDLED_FAMILY: &str = "Inter";

const FONT_STACK: [FontFamilyName<'static>; 2] = [
    FontFamilyName::named(BUNDLED_FAMILY),
    FontFamilyName::Generic(GenericFamily::Emoji),
];

const BUNDLED_FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/Inter-Latin.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Latin-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Inter-LatinExt.ttf"),
    include_bytes!("../../../assets/fonts/Inter-LatinExt-Italic.ttf"),
];

/// The fonts text is laid out with, and what laying out needs to keep between paragraphs.
///
/// The fonts are the ones bundled in `assets/fonts/`, built into the program, and the platform's emoji font when
/// one is added ([`Fonts::add_emoji_font`]). The system's fonts are never scanned.
pub struct Fonts {
    font_context: FontContext,
    layout_context: LayoutContext<Highlighted>,
    font_data_by_blob: HashMap<(u64, u32), FontData>,
    emoji_font_identity: Option<Vec<u8>>,
}

impl std::fmt::Debug for Fonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fonts").finish_non_exhaustive()
    }
}

impl Fonts {
    /// Loads the bundled fonts.
    #[must_use]
    pub fn bundled() -> Self {
        let mut font_context = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
            source_cache: SourceCache::default(),
        };
        let mut font_data_by_blob = HashMap::new();
        for font_file in BUNDLED_FONT_FILES {
            let shared_bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(font_file);
            let blob = Blob::new(Arc::clone(&shared_bytes));
            let blob_id = blob.id();
            for (_, fonts) in font_context.collection.register_fonts(blob, None) {
                for font in fonts {
                    let index = font.index();
                    font_data_by_blob.insert(
                        (blob_id, index),
                        FontData::new(Arc::clone(&shared_bytes), index),
                    );
                }
            }
        }
        Self {
            font_context,
            layout_context: LayoutContext::new(),
            font_data_by_blob,
            emoji_font_identity: None,
        }
    }

    /// Adds the font file at `font_file` as the emoji font: text the bundled fonts cannot draw, and every emoji, is
    /// drawn in it. The file is mapped into memory, not read, so a large font such as Apple Color Emoji costs nothing
    /// until a glyph of it is drawn. The fonts stay as they were when the file cannot be opened.
    pub fn add_emoji_font(&mut self, font_file: &Path) {
        let source = SourceInfo::new(SourceId::new(), SourceKind::Path(Arc::from(font_file)));
        let Some(blob) = self.font_context.source_cache.get(&source) else {
            return;
        };
        let shared_bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(blob.clone());
        let blob_id = blob.id();
        let mut emoji_families = Vec::new();
        for (family, fonts) in self.font_context.collection.register_fonts(blob.clone(), None) {
            emoji_families.push(family);
            for font in fonts {
                let index = font.index();
                self.font_data_by_blob.insert(
                    (blob_id, index),
                    FontData::new(Arc::clone(&shared_bytes), index),
                );
            }
        }
        self.font_context
            .collection
            .set_generic_families(GenericFamily::Emoji, emoji_families.into_iter());
        self.emoji_font_identity = Some(crate::fingerprint::font_file_identity(blob.data()));
    }

    /// Eight bytes that change whenever the fonts or the way lines break change, so that a note height saved in
    /// one text layout environment is never taken for a height in another.
    #[must_use]
    pub fn layout_fingerprint(&self) -> [u8; 8] {
        crate::fingerprint::layout_fingerprint(
            &BUNDLED_FONT_FILES,
            self.emoji_font_identity.as_deref(),
        )
    }

    /// Lays out one paragraph in lines no wider than `text_width` pixels.
    pub fn lay_out_paragraph(
        &mut self,
        paragraph: Paragraph<'_>,
        text_width: u16,
    ) -> ParagraphLayout {
        let style = paragraph.style;
        let mut builder =
            self.layout_context
                .ranged_builder(&mut self.font_context, paragraph.text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(FontFamily::List(
            FONT_STACK[..].into(),
        )));
        builder.push_default(StyleProperty::FontSize(f32::from(style.font_size)));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
            style.weight,
        ))));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(f32::from(
            style.line_height,
        ))));
        builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        for styled in paragraph.styled_ranges {
            let range = styled.range.clone();
            let text_style = styled.style;
            if text_style.contains(TextStyle::BOLD) {
                builder.push(
                    StyleProperty::FontWeight(FontWeight::new(f32::from(style.bold_weight))),
                    range.clone(),
                );
            }
            if text_style.contains(TextStyle::ITALIC) {
                builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
            }
            if text_style.contains(TextStyle::UNDERLINE) {
                builder.push(StyleProperty::Underline(true), range.clone());
            }
            if text_style.contains(TextStyle::STRIKETHROUGH) {
                builder.push(StyleProperty::Strikethrough(true), range.clone());
            }
            if text_style.contains(TextStyle::HIGHLIGHT) {
                builder.push(StyleProperty::Brush(Highlighted(true)), range);
            }
        }
        let mut layout = builder.build(paragraph.text);
        layout.set_alignment(Alignment::Start, AlignmentOptions::default());
        layout.break_all_lines(Some(f32::from(text_width)));
        let mut laid_out =
            ParagraphLayout::from_parley(&layout, style.line_height, &self.font_data_by_blob);
        laid_out.words = words_of(&layout, paragraph.text);
        laid_out.broken_inside_a_word =
            lines_broken_inside_a_word(laid_out.lines(), paragraph.text);
        laid_out
    }
}
