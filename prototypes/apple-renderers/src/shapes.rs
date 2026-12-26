//! Turns a display list into one flat array of shapes, in the order they are drawn, for one instanced draw call.
//! Glyphs, paths and shadows become tiles of an atlas, whose pixels Skia's processor rasteriser makes once.
use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Rect, Scale};

use crate::tiles::{Tile, Tiles};

pub const FILL: u32 = 0;
pub const FADE: u32 = 1;
pub const ROUNDED: u32 = 2;
pub const MASK: u32 = 3;
pub const COLOURS: u32 = 4;
/// A fill of whole pixels that hides what is behind it.
pub const SOLID: u32 = 5;
/// A mask from the atlas with no rounded clip around it, as nearly every glyph is.
pub const PLAIN_MASK: u32 = 6;
/// A fading fill of whole pixels with no rounded clip around it.
pub const PLAIN_FADE: u32 = 7;
/// Below this many device pixels on its shorter side an opaque fill is not cut into a solid middle and its edges.
const LEAST_CUT: f32 = 32.0;

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub rect: [f32; 4],
    pub more: [f32; 4],
    pub colour: [f32; 4],
    pub kind: u32,
    pub clip: u32,
    pub unused: [u32; 2],
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct RoundedClip {
    pub rect: [f32; 4],
    pub rounded: [f32; 4],
    pub radius: f32,
    pub unused: [f32; 7],
}

/// What was drawn another way than Skia draws it, counted.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inexact {
    pub faded_groups: usize,
    pub turned_shapes: usize,
    pub nested_rounded_clips: usize,
}

#[derive(Default)]
pub struct Shapes {
    pub shapes: Vec<Shape>,
    pub clips: Vec<RoundedClip>,
    pub inexact: Inexact,
}

/// A place in device pixels: `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy)]
pub struct Placed {
    pub matrix: [f32; 6],
    opacity: f32,
    clip: u32,
}

impl Placed {
    pub fn is_upright(&self) -> bool {
        self.matrix[1] == 0.0 && self.matrix[2] == 0.0
    }
    pub const fn scale(&self) -> f32 {
        self.matrix[0]
    }
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c, d, e, f] = self.matrix;
        (a * x + c * y + e, b * x + d * y + f)
    }
    fn then_inner(&self, [a2, b2, c2, d2, e2, f2]: [f32; 6]) -> [f32; 6] {
        let [a, b, c, d, e, f] = self.matrix;
        [
            a * a2 + c * b2,
            b * a2 + d * b2,
            a * c2 + c * d2,
            b * c2 + d * d2,
            a * e2 + c * f2 + e,
            b * e2 + d * f2 + f,
        ]
    }
    pub fn rect(&self, rect: Rect) -> [f32; 4] {
        let (left, top) = self.point(rect.origin.x, rect.origin.y);
        let (right, bottom) = self.point(
            rect.origin.x + rect.size.width,
            rect.origin.y + rect.size.height,
        );
        [left, top, right, bottom]
    }
}

impl Shapes {
    /// Takes out the last fill that hides the whole screen with everything behind it, and gives its colour.
    pub fn take_background(&mut self, screen: [f32; 2]) -> Option<[f32; 4]> {
        let covers = |shape: &Shape| {
            let clip = self.clips[shape.clip as usize].rect;
            let low = |axis: usize| shape.rect[axis].max(clip[axis]) <= 0.0;
            let high = |axis: usize| shape.rect[axis + 2].min(clip[axis + 2]) >= screen[axis];
            shape.kind == SOLID && low(0) && low(1) && high(0) && high(1)
        };
        let last = self.shapes.iter().rposition(covers)?;
        let colour = self.shapes[last].colour;
        self.shapes.drain(..=last);
        Some(colour)
    }

    pub fn take(&mut self, list: &DisplayList, scale: Scale, screen: [f32; 2], tiles: &mut Tiles) {
        self.shapes.clear();
        self.clips.clear();
        self.inexact = Inexact::default();
        self.clips.push(RoundedClip {
            rect: [0.0, 0.0, screen[0], screen[1]],
            ..RoundedClip::default()
        });
        let placed = Placed {
            matrix: [scale.0, 0.0, 0.0, scale.0, 0.0, 0.0],
            opacity: 1.0,
            clip: 0,
        };
        self.visit(list, placed, tiles);
    }

    fn push(&mut self, kind: u32, rect: [f32; 4], more: [f32; 4], colour: Colour, placed: Placed) {
        let clip = self.clips[placed.clip as usize].rect;
        if rect[2] <= clip[0] || rect[0] >= clip[2] || rect[3] <= clip[1] || rect[1] >= clip[3] {
            return;
        }
        let alpha = f32::from(colour.alpha) / 255.0 * placed.opacity;
        let square = self.clips[placed.clip as usize].radius == 0.0;
        let opaque = kind == FILL && alpha >= 1.0 && square;
        let whole = rect.iter().all(|side| side.fract() == 0.0);
        if opaque && !whole && (rect[2] - rect[0]).min(rect[3] - rect[1]) >= LEAST_CUT {
            let [left, top, right, bottom] = rect;
            let [l, t, r, b] = [left.ceil(), top.ceil(), right.floor(), bottom.floor()];
            for piece in [
                [l, t, r, b],
                [left, top, right, t],
                [left, b, right, bottom],
                [left, t, l, b],
                [r, t, right, b],
            ] {
                if piece[2] > piece[0] && piece[3] > piece[1] {
                    self.push(FILL, piece, more, colour, placed);
                }
            }
            return;
        }
        let kind = match kind {
            FILL if opaque && whole => SOLID,
            MASK if square => PLAIN_MASK,
            FADE if square && whole => PLAIN_FADE,
            kind => kind,
        };
        let part = |channel: u8| f32::from(channel) / 255.0 * alpha;
        self.shapes.push(Shape {
            rect,
            more,
            colour: [
                part(colour.red),
                part(colour.green),
                part(colour.blue),
                alpha,
            ],
            kind,
            clip: placed.clip,
            unused: [0; 2],
        });
    }

    fn push_tile(&mut self, tile: Tile, at: [f32; 2], colour: Colour, placed: Placed) {
        let left = at[0] + tile.offset[0];
        let top = at[1] + tile.offset[1];
        let rect = [left, top, left + tile.size[0], top + tile.size[1]];
        let more = [
            tile.place[0],
            tile.place[1],
            tile.place[0] + tile.size[0],
            tile.place[1] + tile.size[1],
        ];
        self.push(
            if tile.in_colour { COLOURS } else { MASK },
            rect,
            more,
            colour,
            placed,
        );
    }

    fn visit(&mut self, list: &DisplayList, placed: Placed, tiles: &mut Tiles) {
        for item in list.items() {
            match item {
                DisplayItem::FillRect { rect, colour } => {
                    self.note_turned(placed);
                    self.push(FILL, placed.rect(*rect), [0.0; 4], *colour, placed);
                }
                DisplayItem::FillRectFadingDown { rect, colour } => {
                    self.push(
                        FADE,
                        placed.rect(*rect),
                        [1.0, 0.0, 0.0, 0.0],
                        *colour,
                        placed,
                    );
                }
                DisplayItem::FillRectFadingUp { rect, colour } => {
                    self.push(
                        FADE,
                        placed.rect(*rect),
                        [0.0, 1.0, 0.0, 0.0],
                        *colour,
                        placed,
                    );
                }
                DisplayItem::FillRoundedRect {
                    rect,
                    corner_radius,
                    colour,
                } => {
                    self.note_turned(placed);
                    let radius = corner_radius * placed.scale();
                    self.push(
                        ROUNDED,
                        placed.rect(*rect),
                        [radius, 0.0, 0.0, 0.0],
                        *colour,
                        placed,
                    );
                }
                DisplayItem::GlyphRun(run) => {
                    self.note_turned(placed);
                    let Some(mut strike) = tiles.strike(run, placed.scale()) else {
                        continue;
                    };
                    let clip = self.clips[placed.clip as usize].rect;
                    let line = run.font_size * placed.scale() * 2.0;
                    for glyph in run.glyphs.iter() {
                        let (x, y) = placed
                            .point(run.origin.x + glyph.place.x, run.origin.y + glyph.place.y);
                        if y < clip[1] - line
                            || y > clip[3] + line
                            || x < clip[0] - line
                            || x > clip[2] + line
                        {
                            continue;
                        }
                        if let Some((tile, at)) = tiles.glyph(&mut strike, glyph.id, x, y) {
                            self.push_tile(tile, at, run.colour, placed);
                        }
                    }
                }
                DisplayItem::StrokePath {
                    path,
                    width,
                    colour,
                } => {
                    if let Some((tile, at)) = tiles.path(path, Some(*width), &placed) {
                        self.push_tile(tile, at, *colour, placed);
                    }
                }
                DisplayItem::FillPath { path, colour } => {
                    if let Some((tile, at)) = tiles.path(path, None, &placed) {
                        self.push_tile(tile, at, *colour, placed);
                    }
                }
                DisplayItem::RoundedRectShadow(shadow) => {
                    for (tile, rect) in tiles.shadow(shadow, &placed) {
                        let more = [
                            tile.place[0],
                            tile.place[1],
                            tile.place[0] + tile.size[0],
                            tile.place[1] + tile.size[1],
                        ];
                        self.push(MASK, rect, more, shadow.colour, placed);
                    }
                }
                DisplayItem::Clip {
                    rect,
                    corner_radius,
                    items,
                } => {
                    let clip = self.clip(placed, *rect, *corner_radius);
                    self.visit(items, Placed { clip, ..placed }, tiles);
                }
                DisplayItem::Group(group) => {
                    let inner = self.inner(placed, group);
                    self.visit(&group.items, inner, tiles);
                }
                DisplayItem::PlatformViewSlot(_) => {}
            }
        }
    }

    fn note_turned(&mut self, placed: Placed) {
        self.inexact.turned_shapes += usize::from(!placed.is_upright());
    }

    fn clip(&mut self, placed: Placed, rect: Rect, corner_radius: f32) -> u32 {
        let around = self.clips[placed.clip as usize];
        let exact = placed.rect(rect);
        let whole = exact.map(f32::round);
        let mut clip = RoundedClip {
            rect: [
                around.rect[0].max(whole[0]),
                around.rect[1].max(whole[1]),
                around.rect[2].min(whole[2]),
                around.rect[3].min(whole[3]),
            ],
            ..around
        };
        if corner_radius > 0.0 {
            self.inexact.nested_rounded_clips += usize::from(around.radius > 0.0);
            clip.rounded = exact;
            clip.radius = corner_radius * placed.scale();
        }
        self.clips.push(clip);
        u32::try_from(self.clips.len() - 1).unwrap_or(0)
    }

    fn inner(&mut self, placed: Placed, group: &Group) -> Placed {
        let mut matrix = placed.then_inner([1.0, 0.0, 0.0, 1.0, group.offset.x, group.offset.y]);
        let mut step = |by: [f32; 6]| {
            matrix = Placed { matrix, ..placed }.then_inner(by);
        };
        if !group.scaling.is_none() {
            let (about, factor) = (group.scaling.about, group.scaling.factor);
            step([
                factor,
                0.0,
                0.0,
                factor,
                about.x * (1.0 - factor),
                about.y * (1.0 - factor),
            ]);
        }
        if !group.turn.is_none() {
            let (sine, cosine) = group.turn.degrees.to_radians().sin_cos();
            let about = group.turn.about;
            step([
                cosine,
                sine,
                -sine,
                cosine,
                about.x - cosine * about.x + sine * about.y,
                about.y - sine * about.x - cosine * about.y,
            ]);
        }
        if group.opacity < u8::MAX && group.items.items().len() > 1 {
            self.inexact.faded_groups += 1;
        }
        Placed {
            matrix,
            opacity: placed.opacity * f32::from(group.opacity) / 255.0,
            ..placed
        }
    }
}
