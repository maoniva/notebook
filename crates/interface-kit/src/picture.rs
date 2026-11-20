use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use geometry::{Point, Rect, Size};

/// How many units wide and tall the grid a picture is drawn on is.
pub const PICTURE_GRID: f32 = 24.0;

const PEN_WIDTH: f32 = 1.75;

/// A picture on a control: lines, curves and dots on a grid.
///
/// The grid is [`PICTURE_GRID`] units wide and tall, from its top left corner, and is scaled to the picture's size
/// when it is drawn. Lines are drawn with a round pen 1.75 units wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// Its pieces, in order.
    pub steps: &'static [PictureStep],
}

/// One piece of a picture, in units of its grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PictureStep {
    /// Lifts the pen and puts it down here.
    MoveTo(f32, f32),
    /// A straight line to here.
    LineTo(f32, f32),
    /// A cubic Bézier curve to the last point, pulled towards the first two.
    CubicTo(f32, f32, f32, f32, f32, f32),
    /// A filled dot around a middle, with a radius.
    Dot(f32, f32, f32),
}

impl Picture {
    /// Adds the picture to a display list, scaled into `rect`, in `colour`.
    pub fn draw(&self, rect: Rect, colour: Colour, display_list: &mut DisplayList) {
        let scale = rect.size.width / PICTURE_GRID;
        let at = |x: f32, y: f32| {
            Point::new(
                x.mul_add(scale, rect.origin.x),
                y.mul_add(scale, rect.origin.y),
            )
        };
        let mut path_steps = Vec::new();
        let mut dots = Vec::new();
        for step in self.steps {
            match *step {
                PictureStep::MoveTo(x, y) => path_steps.push(PathStep::MoveTo(at(x, y))),
                PictureStep::LineTo(x, y) => path_steps.push(PathStep::LineTo(at(x, y))),
                PictureStep::CubicTo(x1, y1, x2, y2, x, y) => {
                    path_steps.push(PathStep::CubicTo(at(x1, y1), at(x2, y2), at(x, y)));
                }
                PictureStep::Dot(x, y, radius) => {
                    let middle = at(x, y);
                    let radius = radius * scale;
                    dots.push(Rect::new(
                        Point::new(middle.x - radius, middle.y - radius),
                        Size::new(radius * 2.0, radius * 2.0),
                    ));
                }
            }
        }
        if !path_steps.is_empty() {
            display_list.push(DisplayItem::StrokePath {
                path: Path::new(path_steps),
                width: PEN_WIDTH * scale,
                colour,
            });
        }
        for dot in dots {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: dot,
                corner_radius: dot.size.width / 2.0,
                colour,
            });
        }
    }
}
