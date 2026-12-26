//! Counts what a screen's display list holds, by the kinds of item a renderer in GPUI's style draws or does not.
use std::collections::BTreeMap;

use drawing::{DisplayItem, DisplayList, Path, PathStep};
use geometry::Rect;

use crate::scenes::Scene;

#[derive(Default, Clone, Copy)]
struct Count {
    items: usize,
    glyphs: usize,
    points: f64,
}

#[derive(Clone, Copy, PartialEq)]
struct Bounds([f32; 4]);

impl Bounds {
    fn of(rect: Rect, at: (f32, f32, f32)) -> Self {
        let (x, y, scale) = at;
        Self([
            rect.origin.x * scale + x,
            rect.origin.y * scale + y,
            (rect.origin.x + rect.size.width) * scale + x,
            (rect.origin.y + rect.size.height) * scale + y,
        ])
    }
    fn cut(self, other: Self) -> Self {
        Self([
            self.0[0].max(other.0[0]),
            self.0[1].max(other.0[1]),
            self.0[2].min(other.0[2]),
            self.0[3].min(other.0[3]),
        ])
    }
    fn area(self) -> f64 {
        f64::from((self.0[2] - self.0[0]).max(0.0)) * f64::from((self.0[3] - self.0[1]).max(0.0))
    }
}

#[derive(Default)]
struct Counts {
    kinds: BTreeMap<&'static str, Count>,
}

#[derive(Clone, Copy)]
struct Around {
    clip: Bounds,
    at: (f32, f32, f32),
    rounded: bool,
    faded: bool,
    turned: bool,
}

impl Counts {
    fn add(&mut self, kind: &'static str, glyphs: usize, bounds: Bounds, around: Around) {
        let area = bounds.cut(around.clip).area();
        let mut note = |kind| {
            let count = self.kinds.entry(kind).or_default();
            count.items += 1;
            count.glyphs += glyphs;
            count.points += area;
        };
        note(kind);
        note("all items");
        if around.rounded {
            note("  inside a rounded clip");
        }
        if around.faded {
            note("  inside a faded group");
        }
        if around.turned {
            note("  inside a turned group");
        }
    }

    fn visit(&mut self, list: &DisplayList, around: Around) {
        for item in list.items() {
            match item {
                DisplayItem::FillRect { rect, .. } => {
                    self.add("filled rectangle", 0, Bounds::of(*rect, around.at), around);
                }
                DisplayItem::FillRectFadingDown { rect, .. }
                | DisplayItem::FillRectFadingUp { rect, .. } => {
                    self.add("fading rectangle", 0, Bounds::of(*rect, around.at), around);
                }
                DisplayItem::FillRoundedRect { rect, .. } => {
                    self.add("rounded rectangle", 0, Bounds::of(*rect, around.at), around);
                }
                DisplayItem::RoundedRectShadow(shadow) => {
                    let reach = shadow.blur_deviation * 3.0 + shadow.drop;
                    let mut rect = shadow.rect;
                    rect.origin.x -= reach;
                    rect.origin.y -= reach;
                    rect.size.width += 2.0 * reach;
                    rect.size.height += 2.0 * reach;
                    self.add("shadow", 0, Bounds::of(rect, around.at), around);
                }
                DisplayItem::GlyphRun(run) => {
                    let mut area = Bounds([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                    for glyph in run.glyphs.iter() {
                        let (x, y) = (run.origin.x + glyph.place.x, run.origin.y + glyph.place.y);
                        area.0[0] = area.0[0].min(x);
                        area.0[1] = area.0[1].min(y - run.font_size * 0.8);
                        area.0[2] = area.0[2].max(x + run.font_size * 0.5);
                        area.0[3] = area.0[3].max(y + run.font_size * 0.2);
                    }
                    let (x, y, scale) = around.at;
                    let on_screen = Bounds([
                        area.0[0] * scale + x,
                        area.0[1] * scale + y,
                        area.0[2] * scale + x,
                        area.0[3] * scale + y,
                    ]);
                    self.add("glyph run", run.glyphs.len(), on_screen, around);
                }
                DisplayItem::StrokePath { path, width, .. } => {
                    self.add(
                        "stroked path",
                        0,
                        path_bounds(path, *width, around.at),
                        around,
                    );
                }
                DisplayItem::FillPath { path, .. } => {
                    self.add("filled path", 0, path_bounds(path, 0.0, around.at), around);
                }
                DisplayItem::Clip {
                    rect,
                    corner_radius,
                    items,
                } => {
                    let clip = around.clip.cut(Bounds::of(*rect, around.at));
                    let kind = if *corner_radius > 0.0 {
                        "(rounded clip)"
                    } else {
                        "(square clip)"
                    };
                    let count = self.kinds.entry(kind).or_default();
                    count.items += 1;
                    count.points += clip.area();
                    self.visit(
                        items,
                        Around {
                            clip,
                            rounded: around.rounded || *corner_radius > 0.0,
                            ..around
                        },
                    );
                }
                DisplayItem::Group(group) => {
                    let kind = match (
                        group.opacity < 255,
                        group.scaling.is_none(),
                        group.turn.is_none(),
                    ) {
                        (true, ..) => "(faded group)",
                        (_, false, _) => "(scaled group)",
                        (_, _, false) => "(turned group)",
                        _ => "(moved group)",
                    };
                    self.kinds.entry(kind).or_default().items += 1;
                    let (x, y, scale) = around.at;
                    let factor = group.scaling.factor;
                    let about = group.scaling.about;
                    let at = (
                        x + scale * (group.offset.x + about.x * (1.0 - factor)),
                        y + scale * (group.offset.y + about.y * (1.0 - factor)),
                        scale * factor,
                    );
                    self.visit(
                        &group.items,
                        Around {
                            at,
                            faded: around.faded || group.opacity < 255,
                            turned: around.turned || !group.turn.is_none(),
                            ..around
                        },
                    );
                }
                DisplayItem::PlatformViewSlot(_) => {
                    self.kinds.entry("(platform view slot)").or_default().items += 1
                }
            }
        }
    }
}

fn path_bounds(path: &Path, width: f32, at: (f32, f32, f32)) -> Bounds {
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for step in path.steps() {
        let (PathStep::MoveTo(to) | PathStep::LineTo(to) | PathStep::CubicTo(_, _, to)) = step;
        bounds = [
            bounds[0].min(to.x),
            bounds[1].min(to.y),
            bounds[2].max(to.x),
            bounds[3].max(to.y),
        ];
    }
    let (x, y, scale) = at;
    let half = width / 2.0;
    Bounds([
        (bounds[0] - half) * scale + x,
        (bounds[1] - half) * scale + y,
        (bounds[2] + half) * scale + x,
        (bounds[3] + half) * scale + y,
    ])
}

/// Writes one table for each scene, over all its frames, per frame.
pub fn write(scenes: &[Scene]) {
    for scene in scenes {
        let mut counts = Counts::default();
        let points = (f64::from(scene.size.width) * f64::from(scene.size.height))
            / f64::from(scene.scale.0 * scene.scale.0);
        let whole = Bounds([
            0.0,
            0.0,
            f32::from(scene.size.width) / scene.scale.0,
            f32::from(scene.size.height) / scene.scale.0,
        ]);
        for frame in &scene.frames {
            counts.visit(
                frame,
                Around {
                    clip: whole,
                    at: (0.0, 0.0, 1.0),
                    rounded: false,
                    faded: false,
                    turned: false,
                },
            );
        }
        println!(
            "\n{} ({} frames, {}x{})",
            scene.name,
            scene.frames.len(),
            scene.size.width,
            scene.size.height
        );
        #[expect(clippy::cast_precision_loss)]
        for (kind, count) in &counts.kinds {
            let frames = scene.frames.len() as f64;
            println!(
                "{kind:28} items={:8.1} glyphs={:8.1} screens={:.4}",
                count.items as f64 / frames,
                count.glyphs as f64 / frames,
                count.points / points / frames
            );
        }
    }
}
