use crate::view_tree::view::{LeafWork, View};

/// What kinds of view a view is or holds inside it, which tells which of the kit's walks may leave it out with every
/// view inside it.
///
/// A plain view neither scrolls, lists, opens an overlay, shows views that come and go, has the focus at the start nor
/// holds a leaf that does more than draw, and a plain view that describes nothing is not focusable. Rows and keyed
/// views are mounted later, so a view that holds them may come to hold one focused at the start or one that declares a
/// gesture, as a view that shows another only while a value says so may come to hold the latter.
#[derive(Clone, Copy)]
pub struct ViewsHeld {
    pub only_plain_views: bool,
    pub focusable_views: bool,
    pub perhaps: PerhapsHeld,
}

/// What a view may be, or come to hold, that a walk looks for.
#[derive(Clone, Copy)]
pub struct PerhapsHeld {
    pub focused_at_start: bool,
    pub gestures: bool,
}

impl ViewsHeld {
    pub fn of<A>(view: &View<A>) -> Self {
        let plain = view.scroller.is_none()
            && view.list.is_none()
            && view.rows.is_none()
            && view.keyed.is_none()
            && view.shown_when.is_none()
            && view.overlays.is_empty()
            && !view.focused_at_start
            && (view.leaf.is_none() || view.leaf_work == LeafWork::OnlyDraws);
        let mounts_rows = view.rows.is_some() || view.keyed.is_some();
        Self {
            only_plain_views: plain,
            focusable_views: !plain || view.description.is_some(),
            perhaps: PerhapsHeld {
                focused_at_start: view.focused_at_start || mounts_rows,
                gestures: view.gestures.is_some() || mounts_rows || view.shown_when.is_some(),
            },
        }
    }

    pub fn with_inside(self, inside: impl Iterator<Item = Self>) -> Self {
        inside.fold(self, |held, inside| Self {
            only_plain_views: held.only_plain_views && inside.only_plain_views,
            focusable_views: held.focusable_views || inside.focusable_views,
            perhaps: PerhapsHeld {
                focused_at_start: held.perhaps.focused_at_start || inside.perhaps.focused_at_start,
                gestures: held.perhaps.gestures || inside.perhaps.gestures,
            },
        })
    }
}
