use std::collections::HashMap;
use std::ops::Range;
use std::time::{Duration, Instant};

use parley::fontique::{Collection, CollectionOptions, GenericFamily, SourceCache};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontVariations, FontWeight, Layout, LayoutContext, LineHeight,
    StyleProperty,
};

use crate::cascade::Cascade;
use crate::text::{Document, Paragraph, Splice};

pub type TextLayout = Layout<()>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub scale: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub tracking: f32,
    pub optical_size: f32,
    pub width: f32,
    pub margin: f32,
}

pub const UIKIT_TRACKING_AT_17: f32 = 0.0;
pub const PAD_TOP: f32 = 8.0;

impl Style {
    pub fn notes(scale: f32, width_points: f32, margin_points: f32) -> Self {
        Self {
            scale,
            font_size: 17.0,
            line_height: 22.0,
            tracking: UIKIT_TRACKING_AT_17,
            optical_size: 17.0,
            width: (width_points - 2.0 * margin_points).max(40.0),
            margin: margin_points,
        }
    }

    fn line_px(&self) -> f32 {
        self.line_height * self.scale
    }

    fn estimate(&self, paragraph: &Paragraph) -> f32 {
        let advance = 0.5 * self.font_size;
        let per_line = (self.width / advance).max(1.0);
        let lines = (paragraph.text.chars().count() as f32 / per_line).ceil().max(1.0);
        lines * self.line_px()
    }
}

pub struct Typesetter {
    pub fonts: FontContext,
    scratch: LayoutContext<()>,
    pub style: Style,
    pub cascade: Option<Cascade>,
    pub system_family: Option<String>,
}

impl Typesetter {
    pub fn new(style: Style) -> Self {
        Self::with_fonts(style, FontContext::new())
    }

    fn with_fonts(style: Style, fonts: FontContext) -> Self {
        Self {
            fonts,
            scratch: LayoutContext::new(),
            style,
            cascade: None,
            system_family: None,
        }
    }

    pub fn with_core_text_cascade(style: Style) -> Self {
        let Some(path) = crate::cascade::base_path() else {
            let mut typesetter = Self::new(style);
            typesetter.cascade = Some(Cascade::new(crate::cascade::base_postscript()));
            return typesetter;
        };
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let system_family = crate::cascade::register_system_ui(&path, &mut collection);
        let fonts = FontContext {
            collection,
            source_cache: SourceCache::default(),
        };
        let mut typesetter = Self::with_fonts(style, fonts);
        typesetter.cascade = Some(Cascade::new(crate::cascade::base_postscript()));
        typesetter.system_family = system_family;
        typesetter
    }

    pub fn layout(&mut self, paragraph: &Paragraph) -> TextLayout {
        let style = self.style;
        let text = paragraph.text.as_str();
        let families = match self.cascade.as_mut() {
            Some(cascade) => cascade.families(text, &mut self.fonts.collection),
            None => Vec::new(),
        };
        let mut builder = self
            .scratch
            .ranged_builder(&mut self.fonts, text, style.scale, true);
        builder.push_default(StyleProperty::FontFamily(GenericFamily::SystemUi.into()));
        builder.push_default(StyleProperty::FontSize(style.font_size));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(
            style.line_height,
        )));
        builder.push_default(StyleProperty::LetterSpacing(style.tracking));
        let variations = format!("\"opsz\" {}", style.optical_size);
        if style.optical_size > 0.0 {
            builder.push_default(StyleProperty::FontVariations(FontVariations::Source(variations.into())));
        }
        for run in &paragraph.bold {
            builder.push(StyleProperty::FontWeight(FontWeight::SEMI_BOLD), run.clone());
        }
        for run in &families {
            let stack = format!("\"{}\", system-ui", run.family);
            builder.push(StyleProperty::FontFamily(FontFamily::Source(stack.into())), run.bytes.clone());
            builder.push(StyleProperty::FontVariations(FontVariations::Source(run.settings(true).into())), run.bytes.clone());
            if run.spacing != 0.0 {
                builder.push(StyleProperty::LetterSpacing(run.spacing), run.bytes.clone());
            }
            for bold in &paragraph.bold {
                let overlap = run.bytes.start.max(bold.start)..run.bytes.end.min(bold.end);
                if !overlap.is_empty() {
                    builder.push(StyleProperty::FontVariations(FontVariations::Source(run.settings(false).into())), overlap);
                }
            }
        }
        let mut layout = builder.build(text);
        layout.break_all_lines(Some(style.width * style.scale));
        layout.set_alignment(Alignment::Start, AlignmentOptions::default());
        layout
    }
}

impl Typesetter {
    pub fn label(&mut self, text: &str, size: f32, bold: bool) -> TextLayout {
        let mut builder = self.scratch.ranged_builder(&mut self.fonts, text, self.style.scale, true);
        builder.push_default(StyleProperty::FontFamily(GenericFamily::SystemUi.into()));
        builder.push_default(StyleProperty::FontSize(size));
        let variations = format!("\"opsz\" {size}");
        builder.push_default(StyleProperty::FontVariations(FontVariations::Source(variations.into())));
        if bold {
            builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
        }
        let mut layout = builder.build(text);
        layout.break_all_lines(None);
        layout
    }
}

pub struct Flow {
    heights: Vec<f32>,
    lines: Vec<u32>,
    tops: Vec<f64>,
    measured: usize,
    cache: HashMap<usize, TextLayout>,
}

fn estimated_lines(height: f32, line_px: f32) -> u32 {
    (height / line_px).round().max(1.0) as u32
}

pub struct Window {
    pub paragraphs: Range<usize>,
    pub measured_now: usize,
}

impl Flow {
    pub fn new(document: &Document, style: &Style) -> Self {
        let heights: Vec<f32> = document
            .paragraphs()
            .iter()
            .map(|paragraph| style.estimate(paragraph))
            .collect();
        let line_px = style.line_height * style.scale;
        let mut flow = Self {
            tops: Vec::with_capacity(heights.len() + 1),
            lines: heights.iter().map(|height| estimated_lines(*height, line_px)).collect(),
            heights,
            measured: 0,
            cache: HashMap::new(),
        };
        flow.retop_from(0);
        flow
    }

    pub fn content_height(&self) -> f64 {
        self.tops[self.heights.len()]
    }

    pub fn measured(&self) -> usize {
        self.measured
    }

    pub fn line_counts(&self) -> &[u32] {
        &self.lines
    }

    pub fn top(&self, index: usize) -> f64 {
        self.tops[index]
    }

    pub fn is_complete(&self) -> bool {
        self.measured == self.heights.len()
    }

    pub fn layout(&self, index: usize) -> Option<&TextLayout> {
        self.cache.get(&index)
    }

    pub fn ensure(&mut self, index: usize, document: &Document, typesetter: &mut Typesetter) -> &TextLayout {
        self.cache
            .entry(index)
            .or_insert_with(|| typesetter.layout(&document.paragraphs()[index]))
    }

    pub fn paragraph_at(&self, y: f64) -> usize {
        let count = self.heights.len();
        self.tops[..count].partition_point(|&top| top <= y).saturating_sub(1)
    }

    pub fn splice(&mut self, splice: Splice, document: &Document, typesetter: &mut Typesetter) {
        let Splice { first, removed, inserted } = splice;
        let exact = first < self.measured;
        let mut layouts = Vec::new();
        let line_px = typesetter.style.line_height * typesetter.style.scale;
        let mut lines = Vec::with_capacity(inserted);
        let heights: Vec<f32> = (first..first + inserted)
            .map(|index| {
                let paragraph = &document.paragraphs()[index];
                if !exact {
                    let height = typesetter.style.estimate(paragraph);
                    lines.push(estimated_lines(height, line_px));
                    return height;
                }
                let layout = typesetter.layout(paragraph);
                let height = layout.height();
                lines.push((layout.len() as u32).max(1));
                layouts.push((index, layout));
                height
            })
            .collect();
        self.heights.splice(first..first + removed, heights);
        self.lines.splice(first..first + removed, lines);
        self.measured = match self.measured {
            measured if measured >= first + removed => measured - removed + inserted,
            measured if measured > first => first + inserted,
            measured => measured,
        };
        let cache = std::mem::take(&mut self.cache);
        self.cache = cache
            .into_iter()
            .filter_map(|(index, layout)| splice.remap(index).map(|index| (index, layout)))
            .collect();
        self.cache.extend(layouts);
        self.retop_from(first);
    }

    pub fn window(
        &mut self,
        document: &Document,
        typesetter: &mut Typesetter,
        span: Range<f64>,
    ) -> Window {
        let before = self.measured;
        while self.measured < self.heights.len() && self.tops[self.measured] < span.end {
            self.measure_next(document, typesetter, true);
        }
        if self.measured > before {
            self.retop_from(self.measured);
        }
        let count = self.heights.len();
        let first = self.tops.partition_point(|&top| top <= span.start).saturating_sub(1);
        let last = self.tops.partition_point(|&top| top < span.end).min(count);
        let paragraphs = first.min(count)..last.max(first.min(count));
        for index in paragraphs.clone() {
            if !self.cache.contains_key(&index) {
                let layout = typesetter.layout(&document.paragraphs()[index]);
                self.cache.insert(index, layout);
            }
        }
        Window {
            paragraphs,
            measured_now: self.measured - before,
        }
    }

    pub fn evict_outside(&mut self, keep: Range<usize>) {
        self.cache.retain(|index, _| keep.contains(index));
    }

    pub fn measure_for(
        &mut self,
        document: &Document,
        typesetter: &mut Typesetter,
        budget: Duration,
    ) -> usize {
        let started = Instant::now();
        let before = self.measured;
        while self.measured < self.heights.len() && started.elapsed() < budget {
            self.measure_next(document, typesetter, false);
        }
        self.retop_from(self.measured);
        self.measured - before
    }

    fn measure_next(&mut self, document: &Document, typesetter: &mut Typesetter, keep: bool) {
        let index = self.measured;
        let layout = typesetter.layout(&document.paragraphs()[index]);
        let height = layout.height();
        self.lines[index] = (layout.len() as u32).max(1);
        if keep {
            self.cache.insert(index, layout);
        }
        self.heights[index] = height;
        self.tops[index + 1] = self.tops[index] + f64::from(height);
        self.measured += 1;
    }

    fn retop_from(&mut self, first: usize) {
        self.tops.truncate(first);
        let mut top = match first {
            0 => 0.0,
            _ => self.tops[first - 1] + f64::from(self.heights[first - 1]),
        };
        for height in &self.heights[first..] {
            self.tops.push(top);
            top += f64::from(*height);
        }
        self.tops.push(top);
    }
}
