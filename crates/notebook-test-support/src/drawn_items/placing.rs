use drawing::{Colour, Group};
use geometry::{Point, Rect, Size, Vector};

use super::{DrawnItem, DrawnShape};

#[derive(Clone, Copy, Debug)]
pub struct Placing {
    factor: f32,
    turned: bool,
    turn_cos: f32,
    turn_sin: f32,
    offset_after_turn_and_factor: Point,
    clip: Rect,
    pub opacity: u8,
}

impl Placing {
    pub const fn app_area(area: Rect) -> Self {
        Self {
            factor: 1.0,
            turned: false,
            turn_cos: 1.0,
            turn_sin: 0.0,
            offset_after_turn_and_factor: Point::new(0.0, 0.0),
            clip: area,
            opacity: u8::MAX,
        }
    }

    fn turned_scaled(&self, point: Point) -> Point {
        let turned = turned_about_origin(point, self.turn_cos, self.turn_sin);
        Point::new(turned.x * self.factor, turned.y * self.factor)
    }

    pub fn point(&self, point: Point) -> Point {
        if !self.turned {
            return Point::new(
                point
                    .x
                    .mul_add(self.factor, self.offset_after_turn_and_factor.x),
                point
                    .y
                    .mul_add(self.factor, self.offset_after_turn_and_factor.y),
            );
        }
        let turned = self.turned_scaled(point);
        Point::new(
            turned.x + self.offset_after_turn_and_factor.x,
            turned.y + self.offset_after_turn_and_factor.y,
        )
    }

    pub fn rect(&self, rect: Rect) -> Rect {
        if !self.turned {
            return Rect::new(
                self.point(rect.origin),
                Size::new(
                    rect.size.width * self.factor,
                    rect.size.height * self.factor,
                ),
            );
        }
        let Rect { origin, size } = rect;
        let corners = [
            origin,
            Point::new(origin.x + size.width, origin.y),
            Point::new(origin.x, origin.y + size.height),
            Point::new(origin.x + size.width, origin.y + size.height),
        ];
        let placed = corners.map(|corner| self.point(corner));
        let left = placed.iter().map(|point| point.x).fold(f32::MAX, f32::min);
        let right = placed.iter().map(|point| point.x).fold(f32::MIN, f32::max);
        let top = placed.iter().map(|point| point.y).fold(f32::MAX, f32::min);
        let bottom = placed.iter().map(|point| point.y).fold(f32::MIN, f32::max);
        Rect::new(Point::new(left, top), Size::new(right - left, bottom - top))
    }

    pub fn length(&self, length: f32) -> f32 {
        length * self.factor
    }

    pub fn moved(self, offset: Vector) -> Self {
        Self {
            offset_after_turn_and_factor: self.point(Point::new(offset.x, offset.y)),
            ..self
        }
    }

    pub fn grouped(self, group: &Group) -> Self {
        let Group { scaling, turn, .. } = group;
        let (turn_sin, turn_cos) = if turn.is_none() {
            (0.0, 1.0)
        } else {
            turn.degrees.to_radians().sin_cos()
        };
        let turned_about = turned_about_origin(turn.about, turn_cos, turn_sin);
        let about = scaling.about;
        let in_group = Point::new(
            scaling.factor.mul_add(
                turn.about.x - turned_about.x,
                about.x.mul_add(1.0 - scaling.factor, group.offset.x),
            ),
            scaling.factor.mul_add(
                turn.about.y - turned_about.y,
                about.y.mul_add(1.0 - scaling.factor, group.offset.y),
            ),
        );
        Self {
            factor: self.factor * scaling.factor,
            turned: self.turned || !turn.is_none(),
            turn_cos: self.turn_cos.mul_add(turn_cos, -(self.turn_sin * turn_sin)),
            turn_sin: self.turn_sin.mul_add(turn_cos, self.turn_cos * turn_sin),
            offset_after_turn_and_factor: self.point(in_group),
            opacity: faded_alpha(self.opacity, group.opacity),
            ..self
        }
    }

    pub fn clipped(self, rect: Rect) -> Option<Self> {
        let clip = self.clip.overlap(self.rect(rect))?;
        Some(Self { clip, ..self })
    }

    pub fn holds_some_of_the_height_between(&self, top: f32, bottom: f32) -> bool {
        let clip = self.clip.edges();
        bottom > clip.top && top < clip.bottom
    }

    pub fn drawn(&self, shape: DrawnShape, colour: Colour, bounds: Rect) -> Option<DrawnItem> {
        let alpha = faded_alpha(colour.alpha, self.opacity);
        if alpha == 0 {
            return None;
        }
        Some(DrawnItem {
            shape,
            colour: Colour { alpha, ..colour },
            bounds: self.clip.overlap(bounds)?,
        })
    }
}

fn turned_about_origin(point: Point, turn_cos: f32, turn_sin: f32) -> Point {
    Point::new(
        point.x.mul_add(turn_cos, -(point.y * turn_sin)),
        point.x.mul_add(turn_sin, point.y * turn_cos),
    )
}

fn faded_alpha(alpha: u8, opacity: u8) -> u8 {
    let faded = (u16::from(alpha) * u16::from(opacity) + 127) / 255;
    u8::try_from(faded).unwrap_or(u8::MAX)
}
