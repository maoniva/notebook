use parley::fontique::{
    Blob, Collection, CollectionOptions, FamilyId, FontInfo, FontInfoOverride, GenericFamily,
    SourceCache, SourceId, SourceInfo, SourceKind,
};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily as FontStack, FontFamilyName, FontStyle,
    FontVariation, FontVariations, FontWeight, IndentOptions, LayoutContext, LineHeight,
    OverflowWrap, PositionedLayoutItem, RangedBuilder, StyleProperty,
};

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use drawing::FontData;

use crate::emoji_sizing::{EmojiSizing, SizedEmojiFont};

use crate::moving::{lines_broken_inside_a_word, words_of};
use crate::paragraph::{Highlighted, ParagraphLayout};
use crate::style::{FontFamily, Paragraph, ParagraphStyle, TextStyle};

const INTER: FontFamilyName<'static> = FontFamilyName::named("Inter");
const EB_GARAMOND: FontFamilyName<'static> = FontFamilyName::named("EB Garamond");
const SYSTEM_FONT_NAME: &str = "the font of the system";
const SYSTEM_FONT: FontFamilyName<'static> = FontFamilyName::named(SYSTEM_FONT_NAME);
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

static SYSTEM_FONT_STACKS: FontStacks = FontStacks {
    text: &[SYSTEM_FONT, INTER, EMOJI],
    emoji_first: &[EMOJI, SYSTEM_FONT, INTER],
};

const fn font_stacks(family: FontFamily) -> &'static FontStacks {
    match family {
        FontFamily::Inter => &INTER_STACKS,
        FontFamily::EbGaramond => &EB_GARAMOND_STACKS,
        FontFamily::System => &SYSTEM_FONT_STACKS,
    }
}

const OPTICAL_SIZE_AXIS: parley::setting::Tag = parley::setting::Tag::new(b"opsz");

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
/// one is added ([`Fonts::add_emoji_font`]). The system's fonts are never scanned: the files of the system's own font
/// are named ([`Fonts::name_system_font_files`]). EB Garamond is given to the layout library, and the system's font
/// opened, when a paragraph first asks for it.
pub struct Fonts {
    font_context: FontContext,
    layout_context: LayoutContext<Highlighted>,
    font_data_by_blob: HashMap<(u64, u32), FontData>,
    emoji_font: Option<EmojiFont>,
    system_font: SystemFont,
    families_registered: Vec<FontFamily>,
    last_digit_zero_width: Option<(ParagraphStyle, f32)>,
}

struct EmojiFont {
    blob_id: u64,
    sized: SizedEmojiFont,
    identity: Vec<u8>,
}

#[derive(Default)]
enum SystemFont {
    #[default]
    NoneToLayOutIn,
    Named(SystemFontFiles),
    Opened {
        identity: Vec<u8>,
    },
}

struct SystemFontFiles {
    upright: PathBuf,
    italic: PathBuf,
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
            system_font: SystemFont::NoneToLayOutIn,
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
            match family {
                FontFamily::Inter => self.register(&INTER_FONT_FILES),
                FontFamily::EbGaramond => self.register(&EB_GARAMOND_FONT_FILES),
                FontFamily::System => self.open_system_font(),
            }
            self.families_registered.push(family);
        }
    }

    /// Names the files of the platform's own font, which text in [`FontFamily::System`] is laid out in. Neither is
    /// opened before a paragraph, or [`Self::layout_fingerprint_in`], first asks for that family. They are then mapped
    /// into memory, not read whole, and not opened again. When either cannot be opened or holds no font, the family is
    /// laid out as Inter.
    pub fn name_system_font_files(&mut self, upright: &Path, italic: &Path) {
        self.system_font = SystemFont::Named(SystemFontFiles {
            upright: upright.to_path_buf(),
            italic: italic.to_path_buf(),
        });
    }

    fn open_system_font(&mut self) {
        let SystemFont::Named(files) = std::mem::take(&mut self.system_font) else {
            return;
        };
        let (Some(upright), Some(italic)) =
            (self.mapped(&files.upright), self.mapped(&files.italic))
        else {
            return;
        };
        if !(holds_a_font(&upright) && holds_a_font(&italic)) {
            return;
        }
        let mut identity = crate::fingerprint::font_file_identity(upright.data());
        identity.extend(crate::fingerprint::font_file_identity(italic.data()));
        self.register_as_system_font(&upright, &files.upright, FontStyle::Normal);
        self.register_as_system_font(&italic, &files.italic, FontStyle::Italic);
        self.system_font = SystemFont::Opened { identity };
    }

    fn mapped(&mut self, font_file: &Path) -> Option<Blob<u8>> {
        let source = SourceInfo::new(SourceId::new(), SourceKind::Path(Arc::from(font_file)));
        self.font_context.source_cache.get(&source)
    }

    fn register_as_system_font(&mut self, blob: &Blob<u8>, font_file: &Path, style: FontStyle) {
        let named_as_system_font = FontInfoOverride {
            family_name: Some(SYSTEM_FONT_NAME),
            style: Some(style),
            ..FontInfoOverride::default()
        };
        let registered = self
            .font_context
            .collection
            .register_fonts(blob.clone(), Some(named_as_system_font));
        self.keep_mapped_font_data(blob, font_file, &registered);
    }

    fn keep_mapped_font_data(
        &mut self,
        blob: &Blob<u8>,
        font_file: &Path,
        registered: &[(FamilyId, Vec<FontInfo>)],
    ) {
        let shared_bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(blob.clone());
        for font in registered.iter().flat_map(|(_, fonts)| fonts) {
            self.font_data_by_blob.insert(
                (blob.id(), font.index()),
                FontData::new(Arc::clone(&shared_bytes), font.index())
                    .mapped_from(Arc::from(font_file)),
            );
        }
    }

    const fn family_laid_out_in(&self, asked_for: FontFamily) -> FontFamily {
        match (asked_for, &self.system_font) {
            (FontFamily::System, SystemFont::NoneToLayOutIn | SystemFont::Named(_)) => {
                FontFamily::Inter
            }
            _ => asked_for,
        }
    }

    /// Every font added so far, in the order they were added: Inter's, the emoji font once one is added, and EB
    /// Garamond's and the system's own font's once a paragraph asks for them.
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
        let Some(blob) = self.mapped(font_file) else {
            return;
        };
        let registered = self
            .font_context
            .collection
            .register_fonts(blob.clone(), None);
        self.keep_mapped_font_data(&blob, font_file, &registered);
        let first_font_family = registered
            .iter()
            .find(|(_, fonts)| fonts.iter().any(|font| font.index() == 0));
        let Some(&(family, _)) = first_font_family else {
            return;
        };
        self.font_context
            .collection
            .set_generic_families(GenericFamily::Emoji, std::iter::once(family));
        let mut identity = crate::fingerprint::font_file_identity(blob.data());
        identity.push(u8::from(sizing == EmojiSizing::CoreText));
        self.emoji_font = Some(EmojiFont {
            blob_id: blob.id(),
            sized: SizedEmojiFont::new(&FontData::new(Arc::new(blob), 0), sizing),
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

    /// [`Self::layout_fingerprint`] for text in `family`, which for the system's own font also changes whenever its
    /// files do, as an update of the system can change them.
    pub fn layout_fingerprint_in(&mut self, family: FontFamily) -> [u8; 8] {
        let fingerprint = self.layout_fingerprint();
        if family != FontFamily::System {
            return fingerprint;
        }
        self.register_when_first_asked_for(family);
        match &self.system_font {
            SystemFont::Opened { identity } => {
                crate::fingerprint::fingerprint_with_bytes(fingerprint, identity)
            }
            SystemFont::NoneToLayOutIn | SystemFont::Named(_) => fingerprint,
        }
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
        let family = self.family_laid_out_in(style.family);
        let stacks = font_stacks(family);
        let mut builder =
            self.layout_context
                .ranged_builder(&mut self.font_context, paragraph.text, 1.0, true);
        push_paragraph_style(&mut builder, style, family);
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

fn push_paragraph_style(
    builder: &mut RangedBuilder<'_, Highlighted>,
    style: ParagraphStyle,
    family: FontFamily,
) {
    builder.push_default(StyleProperty::FontFamily(FontStack::List(
        font_stacks(family).text.into(),
    )));
    builder.push_default(StyleProperty::FontSize(f32::from(style.font_size)));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(f32::from(
        style.weight,
    ))));
    let optical_size = [FontVariation::new(
        OPTICAL_SIZE_AXIS,
        f32::from(style.font_size),
    )];
    if family == FontFamily::System {
        builder.push_default(StyleProperty::FontVariations(FontVariations::from(
            &optical_size,
        )));
    }
    builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(f32::from(
        style.line_height,
    ))));
    builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
}

fn holds_a_font(font_file: &Blob<u8>) -> bool {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    !collection
        .register_fonts(font_file.clone(), None)
        .is_empty()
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
