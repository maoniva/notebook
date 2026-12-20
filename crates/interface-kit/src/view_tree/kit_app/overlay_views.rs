use std::cell::Cell;

use geometry::Point;
use host_contract::{HostEvent, HostEventKind, PointerKind, PointerPhase};

use crate::animation::Animated;
use crate::describing::ControlId;
use crate::theme::Theme;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::{Node, reaches_every_scroll_view};
use crate::view_tree::view::Drag;

/// What the views of the last overlay of views mounted were last shown of the focus, so that the kit walks them to
/// show it only when it changed, the overlay was mounted again or the host's state, which picks the ring's theme,
/// changed, and a scroll or a hover in it walks none of them.
#[derive(Debug, Default)]
pub struct OverlayFocusShown {
    mounted_layout: Option<taffy::NodeId>,
    shown: Cell<Option<FocusShown>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FocusShown {
    focused: ControlId,
    ring_shown: bool,
}

impl OverlayFocusShown {
    /// Forgets what was shown when the overlay of views mounted, `layout`, is another than at the last layout.
    pub fn follow_mounted_layout(&mut self, layout: Option<taffy::NodeId>) {
        if layout != self.mounted_layout {
            self.mounted_layout = layout;
            self.shown.set(None);
        }
    }

    /// Forgets what was shown, as the host's state changed.
    pub fn forget_shown(&self) {
        self.shown.set(None);
    }
}

/// The open overlay of views in `tree`, looked for only when one was mounted at the last layout.
pub fn open_overlay_of_views<A: Clone + 'static>(
    tree: &Node<A>,
    overlay_of_views_mounted: bool,
) -> Option<&Node<A>> {
    if overlay_of_views_mounted {
        tree.open_overlay_of_views()
    } else {
        None
    }
}

/// The views of `tree` that take a pointer or a scroll at `point`: the open overlay of views' when one of its views lies
/// there, and the tree's otherwise.
pub fn views_at<A: Clone + 'static>(
    tree: &Node<A>,
    overlay_of_views_mounted: bool,
    point: Point,
) -> &Node<A> {
    open_overlay_of_views(tree, overlay_of_views_mounted)
        .filter(|overlay| overlay.has_view_at(point))
        .unwrap_or(tree)
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn overlay_of_views_holds(&self, point: Point) -> bool {
        self.open_overlay_of_views()
            .is_some_and(|overlay| overlay.has_view_at(point))
    }

    pub(super) fn views_at(&self, point: Point) -> &Node<A> {
        views_at(&self.tree, self.overlay_of_views_mounted, point)
    }

    pub(super) fn open_overlay_of_views(&self) -> Option<&Node<A>> {
        open_overlay_of_views(&self.tree, self.overlay_of_views_mounted)
    }

    pub(super) fn press_of_path_is_over(
        &self,
        path: u64,
        point: Point,
        kind: PointerKind,
    ) -> Option<bool> {
        self.open_overlay_of_views()
            .and_then(|overlay| overlay.press_of_path_is_over(path, point, kind))
            .or_else(|| self.tree.press_of_path_is_over(path, point, kind))
    }

    pub(super) fn view_of_path_lets_go(&self, path: u64) -> bool {
        self.open_overlay_of_views()
            .is_some_and(|overlay| overlay.view_of_path_lets_go(path))
            || self.tree.view_of_path_lets_go(path)
    }

    pub(super) fn offer_to_scrollers(&self, event: &HostEvent) -> bool {
        match &event.kind {
            HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
                self.views_at(pointer.position).offer_to_scrollers(event)
            }
            HostEventKind::Pointer(pointer) => {
                self.offer_to_the_scrollers_at_first(pointer.position, event)
            }
            HostEventKind::Scroll(scroll) => {
                self.views_at(scroll.position).offer_to_scrollers(event)
            }
            HostEventKind::ScrollerMoved { .. } => {
                self.tree.offer_to_scrollers(event)
                    || self
                        .open_overlay_of_views()
                        .is_some_and(|overlay| overlay.offer_to_scrollers(event))
            }
            _ if reaches_every_scroll_view(event) => {
                let overlay_took = self
                    .open_overlay_of_views()
                    .is_some_and(|overlay| overlay.offer_to_scrollers(event));
                self.tree.offer_to_scrollers(event) || overlay_took
            }
            _ => self.tree.offer_to_scrollers(event),
        }
    }

    fn offer_to_the_scrollers_at_first(&self, point: Point, event: &HostEvent) -> bool {
        let Some(overlay) = self.open_overlay_of_views() else {
            return self.tree.offer_to_scrollers(event);
        };
        let (first, then) = if overlay.has_view_at(point) {
            (overlay, &self.tree)
        } else {
            (&self.tree, overlay)
        };
        first.offer_to_scrollers(event) || then.offer_to_scrollers(event)
    }

    pub(super) fn show_focus_in_overlay_of_views(&self, ring_theme: &Theme) {
        let shown = FocusShown {
            focused: self.focus.focused(),
            ring_shown: self.focus.ring_shows(),
        };
        if !self.overlay_of_views_mounted || self.overlay_focus_shown.shown.get() == Some(shown) {
            return;
        }
        if let Some(overlay) = self.open_overlay_of_views() {
            overlay.show_focus(shown.focused, shown.ring_shown, ring_theme);
            self.overlay_focus_shown.shown.set(Some(shown));
        }
    }

    pub(super) fn drag_at(&self, point: Point) -> Option<&Drag<A>> {
        self.views_at(point).drag_at(point)
    }

    pub(super) fn views_hold_drag_of(&self, value: Animated) -> bool {
        self.tree.holds_drag_of(value)
            || self
                .open_overlay_of_views()
                .is_some_and(|overlay| overlay.holds_drag_of(value))
    }

    pub(super) fn show_views_of_hovered_row(&self, point: Option<Point>) {
        self.tree
            .show_views_of_hovered_row(point.filter(|point| !self.overlay_of_views_holds(*point)));
    }
}
