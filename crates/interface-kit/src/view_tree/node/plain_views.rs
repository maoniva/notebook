use crate::view_tree::view::View;

/// Whether a view neither scrolls, lists, opens an overlay, shows views that come and go, has the focus at the start
/// nor holds a leaf that does more than draw.
pub fn is_plain<A: 'static>(view: &View<A>) -> bool {
    view.scroller.is_none()
        && view.list.is_none()
        && view.rows.is_none()
        && view.keyed.is_none()
        && view.shown_when.is_none()
        && view.overlays.is_empty()
        && !view.focused_at_start
        && view.leaf.as_ref().is_none_or(|leaf| leaf.only_draws())
}
