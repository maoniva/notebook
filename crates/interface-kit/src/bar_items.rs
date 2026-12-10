use geometry::Size;
use reactive_values::ValueData;

use crate::view_tree::{ListRows, Property, View, column, views_by_key};
use crate::{BarButtonContent, Theme};

/// The items of a bar, from the leading end: a list of views that stay, or views that come and go as a property changes,
/// from [`bar_items_by_key`].
#[derive(Debug)]
pub struct BarItems<A> {
    pub(crate) in_turn: View<A>,
}

impl<A> From<Vec<View<A>>> for BarItems<A> {
    fn from(items: Vec<View<A>>) -> Self {
        let mut in_turn = column(());
        in_turn.children = items;
        Self { in_turn }
    }
}

/// The items of a bar as a property lists them, one view for each by key, as [`views_by_key`] sets them up.
///
/// An item that stays listed keeps its view, so a press held on it, or a segmented control's slide, goes on as others come
/// and go, and an item no longer listed leaves no gap.
///
/// Each item's key is its own, a divider's too: two items of one key panic, as does the key 0.
///
/// A view set up as an item is named after `name` and its key, and is described by them, in place of a name
/// given in its set-up. `row`'s `on_press` sends its
/// action when a press goes down on an item whose view takes none itself; a button that sends its own with
/// [`View::on_release`] leaves it `None`.
#[must_use]
pub fn bar_items_by_key<A, D, P>(
    name: &'static str,
    items: impl Property<Vec<D>>,
    row: ListRows<A, D, P>,
) -> BarItems<A>
where
    A: 'static,
    D: Clone + PartialEq + ValueData + 'static,
    P: Copy + 'static,
{
    BarItems {
        in_turn: views_by_key(name, items, row),
    }
}

/// One item of a bar as [`bar_size`] counts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarItemSized<'a> {
    /// A button that shows this.
    Button(&'a BarButtonContent),
    /// A divider.
    Divider,
    /// A segmented control of this many segments.
    SegmentedControl {
        /// How many segments it has.
        segments: u16,
    },
}

impl BarItemSized<'_> {
    fn width(self, theme: &Theme) -> f32 {
        let sizes = &theme.sizes;
        match self {
            Self::Button(content) => content.width(theme),
            Self::Divider => divider_width(theme),
            Self::SegmentedControl { segments } => f32::from(segments).mul_add(
                f32::from(sizes.segment_width),
                f32::from(sizes.segment_lead),
            ),
        }
    }
}

/// The width and height of a [`crate::bar`] of `items` in `theme`, for placing it before its views are laid out.
///
/// A [`crate::scrolled_bar`] as wide as this has no need to scroll.
#[must_use]
pub fn bar_size(theme: &Theme, items: &[BarItemSized<'_>]) -> Size {
    let sizes = &theme.sizes;
    let gap = f32::from(sizes.control_gap);
    let items_and_gaps_after: f32 = items.iter().map(|item| item.width(theme) + gap).sum();
    let gap_after_the_last = if items.is_empty() { 0.0 } else { gap };
    Size::new(
        items_and_gaps_after - gap_after_the_last + f32::from(sizes.row_side_padding * 2),
        bar_height(theme),
    )
}

pub fn bar_height(theme: &Theme) -> f32 {
    f32::from(theme.sizes.control_size + theme.sizes.row_end_padding * 2)
}

pub fn divider_width(theme: &Theme) -> f32 {
    f32::from(theme.sizes.divider_width + theme.sizes.divider_side_room * 2)
}
