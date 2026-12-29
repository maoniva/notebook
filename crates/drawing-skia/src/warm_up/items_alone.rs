use std::collections::HashSet;
use std::mem::{Discriminant, discriminant};

use drawing::{DisplayItem, DisplayList, Group, PathStep};
use geometry::{Point, Rect, Scale, Size};

/// The display lists for each kind of item `display_list` draws, each holding the first item of that kind alone
/// inside the clips and groups around it, for drawing apart from the rest: one with the item whole, one with it cut
/// through its middle by a clip on whole device pixels at `scale`, and, inside a clip with rounded corners, one with
/// that clip moved so that a rounded corner crosses the item. Ganesh compiles a draw it batches with others of its
/// kind apart from the same draw alone, a draw a clip cuts apart from the same draw whole, and a draw a rounded corner
/// crosses apart from the same draw inside the clip's straight edges. An item's kind is its variant, what is around it
/// (a clip, or a group and whether it fades and whether it scales or turns), and for a rectangle whether it lies on
/// whole device pixels.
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
        let bounds = rough_bounds(drawn);
        let mut cut = DisplayList::new();
        if let Some(bounds) = bounds {
            cut.push(DisplayItem::Clip {
                rect: left_half_on_whole_pixels(bounds, self.scale),
                corner_radius: 0.0,
                items: alone.clone(),
            });
        }
        let innermost_rounded_clip = self.around.iter().rposition(|around| {
            matches!(around, DisplayItem::Clip { corner_radius, .. } if *corner_radius > 0.0)
        });
        let mut crossed_by_a_corner = match (bounds, innermost_rounded_clip) {
            (Some(_), Some(_)) => alone.clone(),
            _ => DisplayList::new(),
        };
        let mut middle = bounds.map(middle_of);
        for (index, around) in self.around.iter().enumerate().rev() {
            alone = put_inside(around, alone);
            cut = put_inside(around, cut);
            crossed_by_a_corner = match middle {
                Some(corner) if Some(index) == innermost_rounded_clip => {
                    put_inside(&with_a_corner_on(around, corner), crossed_by_a_corner)
                }
                _ => put_inside(around, crossed_by_a_corner),
            };
            middle = middle.map(|point| in_the_coordinates_around(around, point));
        }
        for drawn_apart in [alone, cut, crossed_by_a_corner] {
            if drawn_apart.items().iter().any(holds_a_draw) {
                self.alone.push(drawn_apart);
            }
        }
    }
}

fn rough_bounds(drawn: &DisplayItem) -> Option<Rect> {
    let points: Vec<Point> = match drawn {
        DisplayItem::FillRect { rect, .. }
        | DisplayItem::FillRectFadingDown { rect, .. }
        | DisplayItem::FillRectFadingUp { rect, .. }
        | DisplayItem::FillRoundedRect { rect, .. }
        | DisplayItem::StrokeRoundedRect { rect, .. } => corners(*rect),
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
        DisplayItem::StrokePath { path, .. } | DisplayItem::FillPath { path, .. } => path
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

fn middle_of(bounds: Rect) -> Point {
    Point::new(
        bounds.origin.x + bounds.size.width / 2.0,
        bounds.origin.y + bounds.size.height / 2.0,
    )
}

fn in_the_coordinates_around(around: &DisplayItem, point: Point) -> Point {
    let DisplayItem::Group(group) = around else {
        return point;
    };
    let (sine, cosine) = group.turn.degrees.to_radians().sin_cos();
    let from_the_turn = (point.x - group.turn.about.x, point.y - group.turn.about.y);
    let turned = Point::new(
        group.turn.about.x + from_the_turn.0.mul_add(cosine, -from_the_turn.1 * sine),
        group.turn.about.y + from_the_turn.0.mul_add(sine, from_the_turn.1 * cosine),
    );
    let scaling = group.scaling;
    Point::new(
        (turned.x - scaling.about.x).mul_add(scaling.factor, scaling.about.x) + group.offset.x,
        (turned.y - scaling.about.y).mul_add(scaling.factor, scaling.about.y) + group.offset.y,
    )
}

fn with_a_corner_on(clip: &DisplayItem, corner: Point) -> DisplayItem {
    match clip {
        DisplayItem::Clip {
            rect,
            corner_radius,
            ..
        } => DisplayItem::Clip {
            rect: Rect::new(corner, rect.size),
            corner_radius: *corner_radius,
            items: DisplayList::new(),
        },
        other => other.clone(),
    }
}

fn holds_a_draw(item: &DisplayItem) -> bool {
    match item {
        DisplayItem::Clip { items, .. } | DisplayItem::Group(Group { items, .. }) => {
            items.items().iter().any(holds_a_draw)
        }
        DisplayItem::PlatformViewSlot(_) => false,
        _ => true,
    }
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
