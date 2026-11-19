use std::ffi::c_void;
use std::time::{Duration, Instant};

use vello::{AaSupport, Scene};
use vello::kurbo::Rect;

use crate::editing::{Outcome, Text};
use crate::geometry::{Caret, Direction, Geometry};
use crate::gpu::{DrawTimes, Gpu, StartupTimes, millis};
use crate::layout::{Flow, PAD_TOP, Style, Typesetter};
use crate::note;
use crate::layout::TextLayout;
use crate::paint::{Knobs, Painter, Palette, Placement};
use crate::pill::{self, Key, Look, Pill, PillState, Request, Room};
use crate::spelling::Spelling;
use crate::text::{Document, Paragraph};

pub const PAD_BOTTOM: f32 = 40.0;
pub const MARGIN: f32 = 20.0;
const KEEP_LAYOUTS: usize = 48;
const MARK_THICKNESS: f64 = 2.0;
const MARK_INSET: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct OpenTimes {
    pub note_ms: f64,
    pub fonts_ms: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameTimes {
    pub layout_ms: f64,
    pub scene_ms: f64,
    pub draw: DrawTimes,
    pub paragraphs: u32,
    pub measured_now: u32,
    pub presented: bool,
    pub pill: Option<Pill>,
    pub pill_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PillDrawn {
    look: Look,
    palette: Palette,
    x: f64,
    y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub inset_top: f64,
    pub inset_bottom: f64,
    pub settle_y: f64,
}

pub struct Editor {
    pub text: Text,
    pub typesetter: Typesetter,
    pub flow: Flow,
    pub painter: Painter,
    pub gpu: Option<Gpu>,
    scene: Scene,
    vertical: Option<(Caret, f64)>,
    pub pill: PillState,
    edits: u64,
    labels: Vec<TextLayout>,
    pub spelling: Spelling,
    pub visible: std::ops::Range<usize>,
    pill_scene: Scene,
    pill_drawn: Option<PillDrawn>,
    pub pill_renders: u64,
}

impl Editor {
    pub fn open(paragraphs: usize, scale: f32, width_points: f32, dark: bool) -> (Self, OpenTimes) {
        let mut times = OpenTimes::default();
        let started = Instant::now();
        let document = Document::new(note::generate(paragraphs));
        times.note_ms = millis(started);
        let started = Instant::now();
        let style = Style::notes(scale, width_points, MARGIN);
        let mut typesetter = match std::env::var("NB_CASCADE").as_deref() {
            Ok("0") => Typesetter::new(style),
            _ => Typesetter::with_core_text_cascade(style),
        };
        typesetter.layout(&Paragraph::plain("a"));
        times.fonts_ms = millis(started);
        let flow = Flow::new(&document, &style);
        let spelling = Spelling::new(document.paragraphs().len());
        let editor = Self {
            text: Text::new(document),
            typesetter,
            flow,
            painter: Painter::new(dark),
            gpu: None,
            scene: Scene::new(),
            vertical: None,
            pill: PillState::default(),
            edits: 0,
            labels: Vec::new(),
            spelling,
            visible: 0..0,
            pill_scene: Scene::new(),
            pill_drawn: None,
            pill_renders: 0,
        };
        (editor, times)
    }

    pub unsafe fn attach(
        &mut self,
        layer: *mut c_void,
        width: u32,
        height: u32,
        support: AaSupport,
    ) -> Result<StartupTimes, String> {
        let (gpu, times) = unsafe { Gpu::new(layer, width, height, support) }?;
        self.gpu = Some(gpu);
        Ok(times)
    }

    pub unsafe fn attach_pill(&mut self, layer: *mut c_void) -> Result<(), String> {
        let (width, height) = pill::layer_pixels(self.scale());
        let gpu = self.gpu.as_mut().ok_or("no gpu")?;
        unsafe { gpu.attach_pill(layer, width, height) }
    }

    fn draw_pill(&mut self, pill: Pill) -> Option<f64> {
        self.pill.look.bold_on = self.is_bold();
        let scale = self.scale();
        let layer = pill::layer_frame(pill.rect, scale);
        let drawn = PillDrawn {
            look: self.pill.look,
            palette: self.painter.palette,
            x: pill.rect.x - layer.x,
            y: pill.rect.y - layer.y,
        };
        if self.pill_drawn == Some(drawn) {
            return None;
        }
        let started = Instant::now();
        let placement = Placement {
            content_x: -layer.x * scale,
            content_y: -layer.y * scale,
            text_x: 0.0,
            text_y: 0.0,
            scale,
            height: layer.height * scale,
        };
        self.pill_labels();
        self.pill_scene.reset();
        self.painter.paint_pill(&mut self.pill_scene, &pill, drawn.look, &self.labels, placement);
        let gpu = self.gpu.as_mut()?;
        if !gpu.draw_pill(&self.pill_scene) {
            return None;
        }
        self.pill_drawn = Some(drawn);
        self.pill_renders += 1;
        Some(millis(started))
    }

    fn scale(&self) -> f64 {
        f64::from(self.typesetter.style.scale)
    }

    pub fn content_height(&self) -> f64 {
        f64::from(PAD_TOP + PAD_BOTTOM) + self.flow.content_height() / self.scale()
    }

    pub fn set_width(&mut self, width_points: f32) {
        let current = self.typesetter.style;
        let style = Style {
            width: Style::notes(current.scale, width_points, MARGIN).width,
            ..current
        };
        if style == self.typesetter.style {
            return;
        }
        self.typesetter.style = style;
        self.flow = Flow::new(&self.text.document, &style);
        self.painter.set_knobs(self.painter.knobs);
    }

    pub fn set_type(&mut self, tracking: f32, optical_size: f32) {
        self.typesetter.style.tracking = tracking;
        self.typesetter.style.optical_size = optical_size;
        let style = self.typesetter.style;
        self.flow = Flow::new(&self.text.document, &style);
        self.painter.set_knobs(self.painter.knobs);
    }

    pub fn set_knobs(&mut self, knobs: Knobs) {
        self.painter.set_knobs(knobs);
    }

    pub fn set_probes(&mut self, probes: Vec<Rect>) {
        self.painter.probes = probes;
    }

    pub fn measure_for(&mut self, budget: Duration) -> bool {
        self.flow.measure_for(&self.text.document, &mut self.typesetter, budget);
        self.flow.is_complete()
    }

    pub fn document(&self) -> &Document {
        &self.text.document
    }

    pub fn geometry(&mut self) -> Geometry<'_> {
        Geometry {
            document: &self.text.document,
            flow: &mut self.flow,
            typesetter: &mut self.typesetter,
        }
    }

    pub fn apply(&mut self, outcome: Outcome) -> Outcome {
        for splice in &outcome.splices {
            self.flow.splice(*splice, &self.text.document, &mut self.typesetter);
            self.painter.splice(*splice);
            self.spelling.splice(*splice, &self.text.document);
        }
        self.vertical = None;
        self.edits += 1;
        outcome
    }

    pub fn set_misspelled(&mut self, paragraph: usize, utf16: &[std::ops::Range<usize>]) {
        let Some(text) = self.text.document.paragraphs().get(paragraph).map(|paragraph| paragraph.text.clone()) else {
            return;
        };
        if self.spelling.set(paragraph, &text, utf16) {
            self.painter.forget(paragraph);
        }
    }

    pub fn is_bold(&self) -> bool {
        let document = &self.text.document;
        document.is_bold(document.selection.range())
    }

    fn place_pill(&mut self, viewport: Viewport) -> Option<Pill> {
        if !self.pill.visible {
            self.pill.placed = None;
            self.pill.latch = None;
            return None;
        }
        let selection = self.text.document.selection;
        let menu = self.pill.menu;
        let key = Key {
            selection,
            edits: self.edits,
            inset_top: viewport.inset_top,
            inset_bottom: viewport.inset_bottom,
            width: viewport.width,
            menu: menu.map(|rect| (rect.x.round() as i64, rect.y.round() as i64, rect.width.round() as i64, rect.height.round() as i64)),
        };
        if let Some((placed, pill)) = self.pill.placed
            && placed == key
        {
            return Some(pill);
        }
        let request = Request {
            selection,
            bounds: self.selection_bounds(),
            room: Room {
                top: viewport.settle_y + viewport.inset_top,
                bottom: viewport.settle_y + viewport.height - viewport.inset_bottom,
                width: viewport.width,
            },
            menu,
        };
        let (placed, latch) = pill::place(&request, self.pill.latch);
        self.pill.latch = Some(latch);
        self.pill.placed = Some((key, placed));
        Some(placed)
    }

    pub fn selection_bounds(&mut self) -> crate::geometry::Rect {
        let selection = self.text.document.selection;
        let range = selection.range();
        if range.is_empty() {
            return self.geometry().caret_rect(Caret {
                offset: selection.focus,
                upstream: selection.upstream,
            });
        }
        let rects = self.geometry().selection_rects(range);
        let Some(first) = rects.first().map(|rect| rect.rect) else {
            return crate::geometry::Rect::default();
        };
        let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x + first.width, first.max_y());
        for rect in rects.iter().map(|rect| rect.rect) {
            left = left.min(rect.x);
            top = top.min(rect.y);
            right = right.max(rect.x + rect.width);
            bottom = bottom.max(rect.max_y());
        }
        crate::geometry::Rect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }

    pub fn reveal_target(&mut self, view: pill::View) -> f64 {
        let selection = self.text.document.selection;
        let caret = self.geometry().caret_rect(Caret {
            offset: selection.focus,
            upstream: selection.upstream,
        });
        pill::reveal(caret, view)
    }

    fn pill_labels(&mut self) -> &[TextLayout] {
        if self.labels.is_empty() {
            self.labels = vec![
                self.typesetter.label("B", 19.0, true),
                self.typesetter.label("Cut", 15.0, false),
                self.typesetter.label("Copy", 15.0, false),
            ];
        }
        &self.labels
    }

    pub fn moved(&mut self, from: Caret, direction: Direction) -> Caret {
        let vertical = matches!(direction, Direction::Up | Direction::Down);
        let goal = self.vertical.filter(|(caret, _)| vertical && *caret == from).map(|(_, x)| x);
        let (caret, goal) = self.geometry().moved(from, direction, goal);
        self.vertical = vertical.then_some((caret, goal));
        caret
    }

    fn marks(&mut self) {
        let scale = self.scale();
        let marked = self.text.document.marked.clone();
        let rects = marked.map(|range| self.geometry().selection_rects(range)).unwrap_or_default();
        self.painter.marks = rects
            .iter()
            .map(|mark| {
                let rect = mark.rect;
                let bottom = ((rect.max_y() - MARK_INSET) * scale).round();
                Rect::new((rect.x * scale).round(), bottom - (MARK_THICKNESS * scale).round(), ((rect.x + rect.width) * scale).round(), bottom)
            })
            .collect();
    }

    pub fn render(&mut self, viewport: Viewport) -> FrameTimes {
        let mut times = FrameTimes::default();
        let scale = self.scale();
        let started = Instant::now();
        let text_top = viewport.y - f64::from(PAD_TOP);
        let span = text_top * scale..(text_top + viewport.height) * scale;
        self.marks();
        let window = self.flow.window(&self.text.document, &mut self.typesetter, span);
        let keep = window.paragraphs.start.saturating_sub(KEEP_LAYOUTS)..window.paragraphs.end + KEEP_LAYOUTS;
        self.flow.evict_outside(keep);
        times.layout_ms = millis(started);
        times.paragraphs = window.paragraphs.len() as u32;
        times.measured_now = window.measured_now as u32;
        let started = Instant::now();
        let placement = Placement {
            content_x: -viewport.x * scale,
            content_y: -viewport.y * scale,
            text_x: f64::from(MARGIN) * scale,
            text_y: f64::from(PAD_TOP) * scale,
            scale,
            height: viewport.height * scale,
        };
        self.visible = window.paragraphs.clone();
        self.painter
            .paint(&mut self.scene, &self.flow, &self.spelling, window.paragraphs, placement);
        times.pill = self.place_pill(viewport);
        times.scene_ms = millis(started);
        if let Some(pill) = times.pill {
            times.pill_ms = self.draw_pill(pill).unwrap_or(0.0);
        }
        let background = self.painter.palette.background;
        if let Some(gpu) = self.gpu.as_mut()
            && let Some(draw) = gpu.draw(&self.scene, background)
        {
            times.draw = draw;
            times.presented = true;
        }
        times
    }
}
