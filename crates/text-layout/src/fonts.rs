use parley::fontique::{
    Blob, Collection, CollectionOptions, GenericFamily, SourceCache, SourceId, SourceInfo,
    SourceKind,
};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily as FontStack, FontFamilyName, FontStyle,
    FontWeight, IndentOptions, LayoutContext, LineHeight, OverflowWrap, PositionedLayoutItem,
    StyleProperty,
};

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use drawing::FontData;

use crate::emoji_sizing::{EmojiSizing, SizedEmojiFont};

use crate::moving::{lines_broken_inside_a_word, words_of};
use crate::paragraph::{Highlighted, ParagraphLayout};
use crate::style::{FontFamily, Paragraph, ParagraphStyle, TextStyle};

const INTER: FontFamilyName<'static> = FontFamilyName::named("Inter");
const EB_GARAMOND: FontFamilyName<'static> = FontFamilyName::named("EB Garamond");
const EMOJI: FontFamilyName<'static> = FontFamilyName::Generic(GenericFamily::Emoji);

struct FontStacks {
    text: &'static [FontFamilyName<'static>],
    emoji_first: &'static [FontFamilyName<'static>],
}

static INTER_STACKS: FontStacks = FontStacks {
    text: &[INTER, EMOJI],
    emoji_first: &[EMOJI, INTER],
};

static EB_GARAMOND_STACKS: FontStacks = FontStacks {
    text: &[EB_GARAMOND, INTER, EMOJI],
    emoji_first: &[EMOJI, EB_GARAMOND, INTER],
};

const fn font_files(family: FontFamily) -> &'static [&'static [u8]] {
    match family {
        FontFamily::Inter => &INTER_FONT_FILES,
        FontFamily::EbGaramond => &EB_GARAMOND_FONT_FILES,
    }
}

const fn font_stacks(family: FontFamily) -> &'static FontStacks {
    match family {
        FontFamily::Inter => &INTER_STACKS,
        FontFamily::EbGaramond => &EB_GARAMOND_STACKS,
    }
}

const EMOJI_VARIATION_SELECTOR: char = '\u{fe0f}';

const INTER_FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/Inter-Latin.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Latin-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Inter-LatinExt.ttf"),
    include_bytes!("../../../assets/fonts/Inter-LatinExt-Italic.ttf"),
];

const EB_GARAMOND_FONT_FILES: [&[u8]; 2] = [
    include_bytes!("../../../assets/fonts/EBGaramond.ttf"),
    include_bytes!("../../../assets/fonts/EBGaramond-Italic.ttf"),
];

const BUNDLED_LAYOUT_HASH: u64 =
    crate::fingerprint::bundled_layout_hash(&[&INTER_FONT_FILES, &EB_GARAMOND_FONT_FILES]);

/// The fonts text is laid out with, and what laying out needs to keep between paragraphs.
///
/// The fonts are the ones bundled in `assets/fonts/`, built into the program, and the platform's emoji font when
/// one is added ([`Fonts::add_emoji_font`]). The system's fonts are never scanned. EB Garamond is given to the layout
/// library when a paragraph first asks for it.
pub struct Fonts {
    font_context: FontContext,
    layout_context: LayoutContext<Highlighted>,
    font_data_by_blob: HashMap<(u64, u32), FontData>,
    emoji_font: Option<EmojiFont>,
    families_registered: Vec<FontFamily>,
    last_digit_zero_width: Option<(ParagraphStyle, f32)>,
}

struct EmojiFont {
    blob_id: u64,
    sized: SizedEmojiFont,
    identity: Vec<u8>,
}

struct EmojiSpacing {
    text_range: Range<usize>,
    spacing: f32,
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
        let mut fonts = Self {
            font_context: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: SourceCache::default(),
            },
            layout_context: LayoutContext::new(),
            font_data_by_blob: HashMap::new(),
            emoji_font: None,
            families_registered: Vec::new(),
            last_digit_zero_width: None,
        };
        fonts.register_when_first_asked_for(FontFamily::Inter);
        fonts
    }

    fn register(&mut self, font_files: &[&'static [u8]]) {
        for &font_file in font_files {
            let shared_bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(font_file);
            let blob = Blob::new(Arc::clone(&shared_bytes));
            let blob_id = blob.id();
            for (_, fonts) in self.font_context.collection.register_fonts(blob, None) {
                for font in fonts {
                    let index = font.index();
                    self.font_data_by_blob.insert(
                        (blob_id, index),
                        FontData::new(Arc::clone(&shared_bytes), index),
                    );
                }
            }
        }
    }

    fn register_when_first_asked_for(&mut self, family: FontFamily) {
        if !self.families_registered.contains(&family) {
            self.register(font_files(family));
            self.families_registered.push(family);
        }
    }

    /// Every font added so far, in the order they were added: Inter's, the emoji font once one is added, and EB
    /// Garamond's once a paragraph asks for them.
    #[must_use]
    pub fn font_data(&self) -> Vec<FontData> {
        let mut fonts: Vec<(&(u64, u32), &FontData)> = self.font_data_by_blob.iter().collect();
        fonts.sort_by_key(|(blob_and_index, _)| **blob_and_index);
        fonts.into_iter().map(|(_, font)| font.clone()).collect()
    }

    /// Adds the first font of the font file at `font_file` as the emoji font, sized as `sizing` says: text the
    /// bundled fonts cannot draw, and every emoji, is drawn in it. The file is mapped into memory, not read, so a large
    /// font such as Apple Color Emoji costs nothing until a glyph of it is drawn. The fonts stay as they were when the
    /// file cannot be opened.
    pub fn add_emoji_font(&mut self, font_file: &Path, sizing: EmojiSizing) {
        let source = SourceInfo::new(SourceId::new(), SourceKind::Path(Arc::from(font_file)));
        let Some(blob) = self.font_context.source_cache.get(&source) else {
            return;
        };
        let shared_bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(blob.clone());
        let blob_id = blob.id();
        let mut first_font_family = None;
        for (family, fonts) in self
            .font_context
            .collection
            .register_fonts(blob.clone(), None)
        {
            for font in fonts {
                let index = font.index();
                if index == 0 {
                    first_font_family = Some(family);
                }
                self.font_data_by_blob.insert(
                    (blob_id, index),
                    FontData::new(Arc::clone(&shared_bytes), index)
                        .mapped_from(Arc::from(font_file)),
                );
            }
        }
        let Some(family) = first_font_family else {
            return;
        };
        self.font_context
            .collection
            .set_generic_families(GenericFamily::Emoji, std::iter::once(family));
        let mut identity = crate::fingerprint::font_file_identity(blob.data());
        identity.push(u8::from(sizing == EmojiSizing::CoreText));
        self.emoji_font = Some(EmojiFont {
            blob_id,
            sized: SizedEmojiFont::new(&FontData::new(shared_bytes, 0), sizing),
            identity,
        });
    }

    /// Eight bytes that change whenever the fonts or the way lines break change, so that a note height saved in
    /// one text layout environment is never taken for a height in another. Every bundled family is part of them,
    /// whichever a paragraph asks for.
    #[must_use]
    pub fn layout_fingerprint(&self) -> [u8; 8] {
        crate::fingerprint::layout_fingerprint(
            BUNDLED_LAYOUT_HASH,
            self.emoji_font
                .as_ref()
                .map(|emoji| emoji.identity.as_slice()),
        )
    }

    /// Lays out one paragraph in lines no wider than `text_width` pixels.
    pub fn lay_out_paragraph(
        &mut self,
        paragraph: Paragraph<'_>,
        text_width: u16,
    ) -> ParagraphLayout {
        self.register_when_first_asked_for(paragraph.style.family);
        let mut layout = self.parley_layout(paragraph, text_width, &[]);
        let emoji_spacings = self.core_text_emoji_spacings(&layout);
        if !emoji_spacings.is_empty() {
            layout = self.parley_layout(paragraph, text_width, &emoji_spacings);
        }
        let emoji = self
            .emoji_font
            .as_ref()
            .map(|emoji| (emoji.blob_id, &emoji.sized));
        let mut laid_out = ParagraphLayout::from_parley(
            &layout,
            paragraph.style.line_height,
            &self.font_data_by_blob,
            emoji,
        );
        laid_out.words = words_of(&layout, paragraph.text);
        laid_out.broken_inside_a_word =
            lines_broken_inside_a_word(laid_out.lines(), paragraph.text);
        laid_out
    }

    /// How wide the digit 0 is in text of `style` that is not bold, in pixels: the measure a first line's indent is
    /// counted in.
    pub fn digit_zero_width(&mut self, style: ParagraphStyle) -> f32 {
        if let Some((last_style, width)) = self.last_digit_zero_width
            && last_style == style
        {
            return width;
        }
        let width = self
            .lay_out_paragraph(Paragraph::plain("0", style), u16::MAX)
            .width();
        self.last_digit_zero_width = Some((style, width));
        width
    }

    fn core_text_emoji_spacings(&self, layout: &parley::Layout<Highlighted>) -> Vec<EmojiSpacing> {
        let Some(emoji) = self.emoji_font.as_ref() else {
            return Vec::new();
        };
        let mut spacings = Vec::new();
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let run = glyph_run.run();
                if run.font().data.id() != emoji.blob_id || run.font().index != 0 {
                    continue;
                }
                for cluster in run.clusters() {
                    let Some(sized) = emoji
                        .sized
                        .core_text_emoji(run.font_size(), cluster.advance())
                    else {
                        return Vec::new();
                    };
                    spacings.push(EmojiSpacing {
                        text_range: cluster.text_range(),
                        spacing: sized.advance - cluster.advance(),
                    });
                }
            }
        }
        spacings
    }

    fn parley_layout(
        &mut self,
        paragraph: Paragraph<'_>,
        text_width: u16,
        emoji_spacings: &[EmojiSpacing],
    ) -> parley::Layout<Highlighted> {
        let style = paragraph.style;
        let stacks = font_stacks(style.family);
        let mut builder =
            self.layout_context
                .ranged_builder(&mut self.font_context, paragraph.text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(FontStack::List(
            stacks.text.into(),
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
        for emoji_presentation in characters_asking_for_emoji_presentation(paragraph.text) {
            builder.push(
                StyleProperty::FontFamily(FontStack::List(stacks.emoji_first.into())),
                emoji_presentation,
            );
        }
        for emoji in emoji_spacings {
            builder.push(
                StyleProperty::LetterSpacing(emoji.spacing),
                emoji.text_range.clone(),
            );
        }
        let mut layout = builder.build(paragraph.text);
        layout.set_alignment(Alignment::Start, AlignmentOptions::default());
        layout.set_text_indent(
            f32::from(paragraph.first_line_indent),
            IndentOptions::default(),
        );
        layout.break_all_lines(Some(f32::from(text_width)));
        layout
    }
}

fn characters_asking_for_emoji_presentation(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut before = None;
    text.char_indices().filter_map(move |(offset, character)| {
        let base = before.replace(offset);
        (character == EMOJI_VARIATION_SELECTOR)
            .then_some(base)
            .flatten()
            .map(|start| start..offset + EMOJI_VARIATION_SELECTOR.len_utf8())
    })
}
