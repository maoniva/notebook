use geometry::{Vector, pixels_from_f64};
use host_contract::{ScrollAxis, ScrollBar, ScrollerName};
use reactive_values::{Derived, Reactive, Readable};

use crate::view_tree::layer::{GroupNumbers, LayerKind, MovingGroupNumbers};
use crate::view_tree::style::{Direction, Style};
use crate::view_tree::view::View;

/// How a scroll view scrolls: the name of its scroller, along which axis, whether a host with scrollers shows its
/// scroll bar, and how far one line of a wheel that clicks moves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollViewOptions {
    /// The name of the host's scroller it keeps, on a host with scrollers.
    pub scroller: ScrollerName,
    /// The axis it scrolls along.
    pub axis: ScrollAxis,
    /// Whether a host with scrollers shows the platform's scroll bar.
    pub scroll_bar: ScrollBar,
    /// How far one line of a wheel that clicks moves it, in pixels.
    pub line_length: f32,
}

/// What the kit keeps of a scroll view between its builder and its mounting: its options, the offset its content
/// layer is moved by, the line length in place of its options', if it comes from a value, and the count, if any, whose
/// every change jumps it back to its start.
#[derive(Clone, Copy, Debug)]
pub struct ScrollerParts {
    pub options: ScrollViewOptions,
    pub offset: Reactive<f64>,
    pub kept_in: Option<Reactive<f64>>,
    pub line_length_from: Option<Derived<f32>>,
    pub start_jump_count: Option<Derived<u32>>,
}

fn moved_up(offset: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(0.0, -pixels_from_f64(offset)),
        ..GroupNumbers::NONE
    }
}

fn moved_left(offset: f64) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(-pixels_from_f64(offset), 0.0),
        ..GroupNumbers::NONE
    }
}

/// A view that scrolls `content` along one axis within its own rectangle, which clips it.
///
/// It is the one view that names a host's scroller (ADR 0015, rule 11 of `docs/architecture.md`): on a host with
/// scrollers it keeps one named `options.scroller`, and on any other it scrolls by a wheel, a trackpad and a finger's
/// drag over it with momentum of its own. Its content is laid out at its own length along the axis, and a scroll moves
/// it by its group's offset alone.
///
/// Only what shows of the content is drawn, in the layer around the scroll view, if any, since the kit has the kind
/// [`LayerKind::ScrolledContent`] off ([`LayersOff::TAKEN_OFF`](crate::LayersOff::TAKEN_OFF)). With that kind on the
/// content is a layer of its own, and its views are drawn one viewport's length past each end of what shows, so most
/// scrolls draw no view.
#[must_use]
pub fn scroll_view<A>(options: ScrollViewOptions, content: View<A>) -> View<A> {
    let offset = Reactive::new_for_kit("scroll offset", 0.0_f64);
    let (direction, numbers): (Direction, fn(f64) -> GroupNumbers) = match options.axis {
        ScrollAxis::Vertical => (Direction::Column, moved_up),
        ScrollAxis::Horizontal => (Direction::Row, moved_left),
    };
    let mut scrolled = View::new(
        "scrolled content",
        Style {
            direction,
            shrink: 0.0,
            ..Style::COLUMN
        },
        vec![content],
    )
    .layer(LayerKind::ScrolledContent);
    scrolled.group_numbers = Some(Box::new(move || {
        MovingGroupNumbers::at_rest(numbers(offset.get()))
    }));
    let mut view = View::new(
        "scroll view",
        Style {
            direction,
            ..Style::COLUMN
        },
        vec![scrolled],
    );
    view.scroller = Some(ScrollerParts {
        options,
        offset,
        kept_in: None,
        line_length_from: None,
        start_jump_count: None,
    });
    view
}

impl<A> View<A> {
    /// The scroll view, or list, writing how far it has scrolled to `kept_in`, a value of the app's, whenever it moves.
    ///
    /// # Panics
    ///
    /// On a view that does not scroll.
    #[must_use]
    pub const fn offset_kept_in(mut self, kept_in: Reactive<f64>) -> Self {
        self.scroller
            .as_mut()
            .expect("only a scroll view keeps its offset in a value")
            .kept_in = Some(kept_in);
        self
    }
}
