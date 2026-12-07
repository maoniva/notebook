use geometry::{Point, Rect, Vector};

use crate::view_tree::{GroupNumbers, LayerKind, Length, Placing, Property, Style, View, column};

/// Where the side panels and the middle part between them lie at a moment, each where its content is laid out, at its
/// whole width, though a panel sliding open or shut lies partly outside the view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidePanelsPlace {
    /// The left panel.
    pub left: Rect,
    /// The middle part.
    pub middle: Rect,
    /// The right panel.
    pub right: Rect,
}

const fn laid_out_at_its_size(content: Rect) -> Style {
    Style {
        width: Length::Fixed(content.size.width),
        height: Length::Fixed(content.size.height),
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    }
}

const fn moved_to(content: Rect) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(content.origin.x, content.origin.y),
        ..GroupNumbers::NONE
    }
}

/// The side panels view: a middle part between a left and a right panel that slide open and shut beside it, each
/// holding its view, a component of the app's, where a property says it lies.
///
/// Each part is laid out at its size from the view's corner and moved to where it lies by its group's offset, in a
/// layer of the kind [`LayerKind::Pane`], so that a panel sliding open or shut, or the middle part moving clear of one,
/// draws nothing again but what newly shows. The view knows nothing of what its parts hold, nor how they move: what
/// says where they lie, such as [`Sidebars`](crate::Sidebars), does.
#[must_use]
pub fn side_panels<A: 'static>(
    place: impl Property<SidePanelsPlace> + Copy + 'static,
    left: View<A>,
    middle: View<A>,
    right: View<A>,
) -> View<A> {
    column((
        column((left,))
            .named("left panel")
            .style_from(place, |place| laid_out_at_its_size(place.left))
            .group_numbers_from(place, |place| moved_to(place.left))
            .layer(LayerKind::Pane),
        column((middle,))
            .named("middle part")
            .style_from(place, |place| laid_out_at_its_size(place.middle))
            .group_numbers_from(place, |place| moved_to(place.middle))
            .layer(LayerKind::Pane),
        column((right,))
            .named("right panel")
            .style_from(place, |place| laid_out_at_its_size(place.right))
            .group_numbers_from(place, |place| moved_to(place.right))
            .layer(LayerKind::Pane),
    ))
    .named("side panels")
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    })
}
