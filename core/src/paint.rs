use std::collections::HashMap;
use std::ops::Range;

use vello::Scene;
use vello::kurbo::{Affine, Circle, Rect};
use vello::peniko::{Color, Fill};

use crate::glyphs::Glyphs;
use crate::layout::{Flow, TextLayout};
use crate::spelling::Spelling;
use crate::underline::{self, SPELLING_DOTS};
use crate::text::Splice;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub background: Color,
    pub text: Color,
    pub probe: Color,
    pub marked: Color,
    pub pill: Color,
    pub pill_shadow: Color,
    pub separator: Color,
    pub pressed: Color,
    pub misspelled: Color,
}

impl Palette {
    pub fn for_appearance(dark: bool) -> Self {
        match dark {
            false => Self {
                background: Color::from_rgb8(255, 255, 255),
                text: Color::from_rgb8(0, 0, 0),
                probe: Color::from_rgb8(0, 0, 255),
                marked: Color::from_rgb8(0, 122, 255),
                pill: Color::from_rgb8(255, 255, 255),
                pill_shadow: Color::from_rgba8(0, 0, 0, 56),
                separator: Color::from_rgba8(60, 60, 67, 60),
                pressed: Color::from_rgba8(0, 0, 0, 22),
                misspelled: Color::from_rgb8(255, 56, 60),
            },
            true => Self {
                background: Color::from_rgb8(0, 0, 0),
                text: Color::from_rgb8(255, 255, 255),
                probe: Color::from_rgb8(0, 0, 255),
                marked: Color::from_rgb8(10, 132, 255),
                pill: Color::from_rgb8(44, 44, 46),
                pill_shadow: Color::from_rgba8(0, 0, 0, 120),
                separator: Color::from_rgba8(235, 235, 245, 50),
                pressed: Color::from_rgba8(255, 255, 255, 36),
                misspelled: Color::from_rgb8(255, 66, 69),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub content_x: f64,
    pub content_y: f64,
    pub text_x: f64,
    pub text_y: f64,
    pub scale: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knobs {
    pub hint: bool,
    pub cache_fragments: bool,
}

pub struct Painter {
    pub palette: Palette,
    pub knobs: Knobs,
    pub probes: Vec<Rect>,
    pub marks: Vec<Rect>,
    fragments: HashMap<usize, Scene>,
    pub(crate) glyphs: Glyphs,
}

impl Painter {
    pub fn new(dark: bool) -> Self {
        Self {
            palette: Palette::for_appearance(dark),
            knobs: Knobs {
                hint: false,
                cache_fragments: true,
            },
            probes: Vec::new(),
            marks: Vec::new(),
            fragments: HashMap::new(),
            glyphs: Glyphs::default(),
        }
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.palette = Palette::for_appearance(dark);
        self.fragments.clear();
    }

    pub fn set_knobs(&mut self, knobs: Knobs) {
        self.knobs = knobs;
        self.fragments.clear();
    }

    pub fn splice(&mut self, splice: Splice) {
        let fragments = std::mem::take(&mut self.fragments);
        self.fragments = fragments
            .into_iter()
            .filter_map(|(index, fragment)| splice.remap(index).map(|index| (index, fragment)))
            .collect();
    }

    pub fn forget(&mut self, paragraph: usize) {
        self.fragments.remove(&paragraph);
    }

    pub fn paint(&mut self, scene: &mut Scene, flow: &Flow, spelling: &Spelling, window: Range<usize>, at: Placement) {
        scene.reset();
        let content = Affine::translate((at.content_x.round(), at.content_y.round()));
        for mark in &self.marks {
            scene.fill(Fill::NonZero, content, self.palette.marked, None, mark);
        }
        for index in window.clone() {
            let Some(layout) = flow.layout(index) else {
                continue;
            };
            let x = (at.content_x + at.text_x).round();
            let y = (at.content_y + at.text_y + flow.top(index)).round();
            let shift = Affine::translate((x, y));
            if !self.knobs.cache_fragments {
                self.glyphs.draw(scene, layout, self.palette.text, self.knobs.hint, shift);
                let mut dots = Scene::new();
                draw_dots(&mut dots, layout, spelling.ranges(index), self.palette.misspelled);
                scene.append(&dots, Some(shift));
                continue;
            }
            let glyphs = &mut self.glyphs;
            let (color, hint, misspelled) = (self.palette.text, self.knobs.hint, self.palette.misspelled);
            let fragment = self.fragments.entry(index).or_insert_with(|| {
                let mut fragment = Scene::new();
                glyphs.draw(&mut fragment, layout, color, hint, Affine::IDENTITY);
                draw_dots(&mut fragment, layout, spelling.ranges(index), misspelled);
                fragment
            });
            scene.append(fragment, Some(shift));
        }
        for probe in &self.probes {
            let rect = Rect::new(
                probe.x0 * at.scale,
                probe.y0 * at.scale,
                probe.x1 * at.scale,
                probe.y1 * at.scale,
            );
            let top = rect.y0 + at.content_y;
            if top > at.height || top + rect.height() < 0.0 {
                continue;
            }
            scene.fill(Fill::NonZero, content, self.palette.probe, None, &rect);
        }
        let keep = window.start.saturating_sub(FRAGMENT_SLACK)..window.end + FRAGMENT_SLACK;
        self.fragments.retain(|index, _| keep.contains(index));
    }
}

fn draw_dots(scene: &mut Scene, layout: &TextLayout, ranges: &[Range<usize>], color: Color) {
    let scale = f64::from(layout.scale());
    let style = SPELLING_DOTS.scaled(scale);
    for span in underline::spans(layout, ranges) {
        for (x, y) in underline::dots(span, style) {
            scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &Circle::new((x, y), style.diameter / 2.0));
        }
    }
}

pub const FRAGMENT_SLACK: usize = 64;
