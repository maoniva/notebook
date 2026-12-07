use std::collections::HashSet;
use std::mem::{Discriminant, discriminant};

use drawing::{DisplayItem, DisplayList, Group, PathStep};
use geometry::{Point, Rect, Scale, Size};

/// Two display lists for each kind of item `display_list` draws, each holding the first item of that kind alone
/// inside the clips and groups around it, for drawing apart from the rest: one with the item whole, and one with it
/// cut through its middle by a clip on whole device pixels at `scale`. Ganesh compiles a draw it batches with others
/// of its kind apart from the same draw alone, and a draw a clip cuts apart from the same draw whole. An item's kind
/// is its variant, what is around it (a clip, or a group and whether it fades and whether it scales or turns), and for
/// a rectangle whether it lies on whole device pixels.
pub fn one_of_each_kind_alone(display_list: &DisplayList, scale: Scale) -> Vec<DisplayList> {
    let mut walk = Walk {
        scale,
        around: Vec::new(),
        kinds_seen: HashSet::new(),
        alone: Vec::new(),
    };
    walk.visit(display_list);
    walk.alone
}

#[derive(Hash, PartialEq, Eq)]
enum AroundKind {
    Clip,
    Group { faded: bool, scaled_or_turned: bool },
}

impl AroundKind {
    fn of(around: &DisplayItem) -> Option<Self> {
        match around {
            DisplayItem::Clip { .. } => Some(Self::Clip),
            DisplayItem::Group(group) => Some(Self::Group {
                faded: group.opacity < u8::MAX,
                scaled_or_turned: !group.scaling.is_none() || !group.turn.is_none(),
            }),
            _ => None,
        }
    }
}

#[derive(Hash, PartialEq, Eq)]
struct ItemKind {
    around: Vec<AroundKind>,
    item: Discriminant<DisplayItem>,
    on_whole_pixels: bool,
}

struct Walk<'list> {
    scale: Scale,
    around: Vec<&'list DisplayItem>,
    kinds_seen: HashSet<ItemKind>,
    alone: Vec<DisplayList>,
}

impl<'list> Walk<'list> {
    fn visit(&mut self, display_list: &'list DisplayList) {
        for item in display_list.items() {
            match item {
                DisplayItem::Clip { items, .. } | DisplayItem::Group(Group { items, .. }) => {
                    self.around.push(item);
                    self.visit(items);
                    self.around.pop();
                }
                DisplayItem::PlatformViewSlot(_) => {}
                drawn => self.keep_if_new(drawn),
            }
        }
    }

    fn keep_if_new(&mut self, drawn: &DisplayItem) {
        let kind = ItemKind {
            around: self
                .around
                .iter()
                .filter_map(|item| AroundKind::of(item))
                .collect(),
            item: discriminant(drawn),
            on_whole_pixels: matches!(drawn, DisplayItem::FillRect { rect, .. } if on_whole_pixels(*rect, self.scale)),
        };
        if !self.kinds_seen.insert(kind) {
            return;
        }
        let mut alone = DisplayList::new();
        alone.push(drawn.clone());
        let mut cut = DisplayList::new();
        if let Some(bounds) = rough_bounds(drawn) {
            cut.push(DisplayItem::Clip {
                rect: left_half_on_whole_pixels(bounds, self.scale),
                corner_radius: 0.0,
                items: alone.clone(),
            });
        }
        for around in self.around.iter().rev() {
            alone = put_inside(around, alone);
            cut = put_inside(around, cut);
        }
        self.alone.push(alone);
        if !cut.items().is_empty() {
            self.alone.push(cut);
        }
    }
}

fn rough_bounds(drawn: &DisplayItem) -> Option<Rect> {
    let points: Vec<Point> = match drawn {
        DisplayItem::FillRect { rect, .. }
        | DisplayItem::FillRectFadingDown { rect, .. }
        | DisplayItem::FillRectFadingUp { rect, .. }
        | DisplayItem::FillRoundedRect { rect, .. } => corners(*rect),
        DisplayItem::RoundedRectShadow(shadow) => corners(shadow.rect),
        DisplayItem::GlyphRun(run) => run
            .glyphs
            .iter()
            .flat_map(|glyph| {
                let place = Point::new(run.origin.x + glyph.place.x, run.origin.y + glyph.place.y);
                [
                    Point::new(place.x, place.y - run.font_size),
                    Point::new(place.x + run.font_size, place.y),
                ]
            })
            .collect(),
        DisplayItem::StrokePath { path, .. } => path
            .steps()
            .iter()
            .flat_map(|step| match *step {
                PathStep::MoveTo(point) | PathStep::LineTo(point) => vec![point],
                PathStep::CubicTo(first, second, end) => vec![first, second, end],
            })
            .collect(),
        DisplayItem::Clip { .. } | DisplayItem::Group(_) | DisplayItem::PlatformViewSlot(_) => {
            Vec::new()
        }
    };
    let left = points.iter().map(|point| point.x).reduce(f32::min)?;
    let top = points.iter().map(|point| point.y).reduce(f32::min)?;
    let right = points.iter().map(|point| point.x).reduce(f32::max)?;
    let bottom = points.iter().map(|point| point.y).reduce(f32::max)?;
    Some(Rect::new(
        Point::new(left, top),
        Size::new(right - left, bottom - top),
    ))
}

fn corners(rect: Rect) -> Vec<Point> {
    vec![
        rect.origin,
        Point::new(
            rect.origin.x + rect.size.width,
            rect.origin.y + rect.size.height,
        ),
    ]
}

fn left_half_on_whole_pixels(bounds: Rect, scale: Scale) -> Rect {
    let on_whole_pixels = |length: f32| (length * scale.0).round() / scale.0;
    let left = on_whole_pixels(bounds.origin.x - 1.0);
    let top = on_whole_pixels(bounds.origin.y - 1.0);
    let middle = on_whole_pixels(bounds.origin.x + bounds.size.width / 2.0);
    let bottom = on_whole_pixels(bounds.origin.y + bounds.size.height + 1.0);
    Rect::new(
        Point::new(left, top),
        Size::new((middle - left).max(1.0 / scale.0), bottom - top),
    )
}

fn on_whole_pixels(rect: Rect, scale: Scale) -> bool {
    [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
    .into_iter()
    .all(|length| (length * scale.0).fract() == 0.0)
}

fn put_inside(around: &DisplayItem, items: DisplayList) -> DisplayList {
    let inside = match around {
        DisplayItem::Clip {
            rect,
            corner_radius,
            ..
        } => DisplayItem::Clip {
            rect: *rect,
            corner_radius: *corner_radius,
            items,
        },
        DisplayItem::Group(group) => DisplayItem::Group(Group {
            offset: group.offset,
            scaling: group.scaling,
            turn: group.turn,
            opacity: group.opacity,
            layer: group.layer,
            items,
        }),
        drawn => drawn.clone(),
    };
    let mut put_inside = DisplayList::new();
    put_inside.push(inside);
    put_inside
}
