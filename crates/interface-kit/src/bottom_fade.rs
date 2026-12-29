use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole_u32};
use reactive_values::Derived;

use crate::{Style, View, column};

/// The rows of paper over the bottom of what fills a phone's screen, each more opaque than the one above it, so that
/// what lies there fades out above the part of the screen the host covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BottomFade {
    /// How many device-independent rows it fades over, up from the bottom.
    pub depth: u32,
    /// The paper it fades to.
    pub paper: Colour,
}

impl BottomFade {
    /// Draws it over the bottom of `size`.
    pub fn draw(self, size: Size, display_list: &mut DisplayList) {
        let Self { depth, paper } = self;
        for row in 0..depth {
            let share = f64::from(row + 1) / f64::from(depth + 1);
            let alpha = geometry::opacity_nearest(f64::from(paper.alpha) * share);
            display_list.push(DisplayItem::FillRect {
                rect: Rect::new(
                    Point::new(0.0, size.height - pixels_from_whole_u32(depth - row)),
                    Size::new(size.width, 1.0),
                ),
                colour: Colour { alpha, ..paper },
            });
        }
    }
}

/// The bottom fade as a view over the bottom of the view it is placed in, which it fills, drawing nothing while `fade`
/// gives none.
#[must_use]
pub fn bottom_fade<A: 'static>(fade: Derived<Option<BottomFade>>) -> View<A> {
    column(())
        .named("bottom fade")
        .style(Style::WHOLE_AREA)
        .draw_from(fade, |fade, context, display_list| {
            if let Some(fade) = fade {
                fade.draw(context.size(), display_list);
            }
        })
}
