//! PROTOTYPE. The layer group of issue 284 in the smallest form this screen needs, and drawing it straight through
//! into today's display list, as a renderer without layers would.

use std::rc::Rc;

use drawing::{DisplayItem, DisplayList, PathStep};
use geometry::{Point, Rect, Scaling, Size, Vector};

/// A component's place in the frame: its own drawing, shared and not copied, and its children's groups above it.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub offset: Vector,
    pub opacity: u8,
    pub key: Option<u64>,
    /// The revision at which the component's own drawing last changed.
    pub content: u64,
    pub clip: Option<Size>,
    pub own: Rc<Vec<DisplayItem>>,
    pub children: Vec<Group>,
}

impl Group {
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Self::count).sum::<usize>()
    }

    /// Draws the group straight through, every item moved to the place in the app area.
    pub fn draw_into(&self, at: Vector, list: &mut DisplayList) {
        let at = Vector::new(at.x + self.offset.x, at.y + self.offset.y);
        let mut inside = DisplayList::new();
        let target = if self.clip.is_some() { &mut inside } else { &mut *list };
        for item in self.own.iter() {
            target.push(moved(item, at));
        }
        for child in &self.children {
            child.draw_into(at, target);
        }
        if let Some(size) = self.clip {
            list.push(DisplayItem::Clip { rect: Rect::new(Point::new(at.x, at.y), size), corner_radius: 0.0, items: inside });
        }
    }
}

fn point(p: Point, by: Vector) -> Point {
    Point::new(p.x + by.x, p.y + by.y)
}

fn rect(r: Rect, by: Vector) -> Rect {
    Rect::new(point(r.origin, by), r.size)
}

fn moved_list(items: &DisplayList, by: Vector) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items.items() {
        list.push(moved(item, by));
    }
    list
}

pub fn moved(item: &DisplayItem, by: Vector) -> DisplayItem {
    match item {
        DisplayItem::FillRect { rect: r, colour } => DisplayItem::FillRect { rect: rect(*r, by), colour: *colour },
        DisplayItem::FillRectFadingDown { rect: r, colour } => DisplayItem::FillRectFadingDown { rect: rect(*r, by), colour: *colour },
        DisplayItem::FillRectFadingUp { rect: r, colour } => DisplayItem::FillRectFadingUp { rect: rect(*r, by), colour: *colour },
        DisplayItem::FillRoundedRect { rect: r, corner_radius, colour } => {
            DisplayItem::FillRoundedRect { rect: rect(*r, by), corner_radius: *corner_radius, colour: *colour }
        }
        DisplayItem::RoundedRectShadow(shadow) => {
            let mut shadow = *shadow;
            shadow.rect = rect(shadow.rect, by);
            DisplayItem::RoundedRectShadow(shadow)
        }
        DisplayItem::GlyphRun(run) => {
            let mut run = run.clone();
            run.origin = point(run.origin, by);
            DisplayItem::GlyphRun(run)
        }
        DisplayItem::StrokePath { path, width, colour } => {
            let steps = path
                .steps()
                .iter()
                .map(|step| match *step {
                    PathStep::MoveTo(p) => PathStep::MoveTo(point(p, by)),
                    PathStep::LineTo(p) => PathStep::LineTo(point(p, by)),
                    PathStep::CubicTo(a, b, c) => PathStep::CubicTo(point(a, by), point(b, by), point(c, by)),
                })
                .collect();
            DisplayItem::StrokePath { path: drawing::Path::new(steps), width: *width, colour: *colour }
        }
        DisplayItem::Clip { rect: r, corner_radius, items } => {
            DisplayItem::Clip { rect: rect(*r, by), corner_radius: *corner_radius, items: moved_list(items, by) }
        }
        DisplayItem::Faded { opacity, items } => DisplayItem::Faded { opacity: *opacity, items: moved_list(items, by) },
        DisplayItem::Scaled { scaling, items } => DisplayItem::Scaled {
            scaling: Scaling::new(point(scaling.about, by), scaling.factor),
            items: moved_list(items, by),
        },
    }
}
