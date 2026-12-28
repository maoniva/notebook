use std::iter::once;
use std::ptr;
use std::rc::Rc;

use geometry::Point;
use host_contract::{HostEvent, HostEventKind, Key, KeyEvent, NamedKey, PointerKind, PointerPhase};

use crate::animation::Animated;
use crate::describing::ControlId;
use crate::keyboard_focus::types_text;
use crate::theme::Theme;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::{Node, reaches_every_scroll_view};
use crate::view_tree::sent::Sent;
use crate::view_tree::view::Drag;

type LeafAndPlace<A> = (Rc<dyn Leaf<A>>, Point);

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn overlay_of_views_holds(&self, point: Point) -> bool {
        self.open_overlays_of_views()
            .into_iter()
            .any(|overlay| overlay.has_view_at(point))
    }

    pub(super) fn topmost_overlay_of_views_holds(&self, point: Point) -> bool {
        self.open_overlays_of_views()
            .last()
            .is_some_and(|topmost| topmost.has_view_at(point))
    }

    pub(super) fn an_overlay_of_views_keeps_key(&self, key: &KeyEvent) -> bool {
        let none_keeps_keys = self
            .overlays_mounted
            .open_overlays_focused_at_start(&self.tree)
            .is_empty();
        if none_keeps_keys || key.key == Key::Named(NamedKey::Escape) {
            return false;
        }
        let focused = self.focus.focused();
        let typed_into_a_field = types_text(key)
            && self
                .open_overlays_of_views()
                .into_iter()
                .any(|overlay| overlay.has_text_input_while_focus_on(focused));
        !typed_into_a_field
    }

    pub(super) fn views_at(&self, point: Point) -> &Node<A> {
        self.overlays_mounted.views_at(&self.tree, point)
    }

    pub(super) fn open_overlays_of_views(&self) -> Vec<&Node<A>> {
        self.overlays_mounted.open_overlays_of_views(&self.tree)
    }

    fn overlay_of_views_with_focused_leaf(
        &self,
        focused: ControlId,
    ) -> Option<(&Node<A>, LeafAndPlace<A>)> {
        self.overlays_mounted
            .open_overlays_of_views_that_may_hold(&self.tree, &self.focus, focused)
            .into_iter()
            .rev()
            .find_map(|overlay| Some((overlay, overlay.focused_leaf(focused)?)))
    }

    pub(super) fn focused_leaf_of_overlay_of_views(
        &self,
        focused: ControlId,
    ) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.overlay_of_views_with_focused_leaf(focused)
            .map(|(_, leaf_and_place)| leaf_and_place)
    }

    pub(super) fn overlay_with_text_input_leaf(&self) -> Option<&Node<A>> {
        if self.overlays_mounted.one_leaf_is_topmost(&self.tree) {
            return (self.tree.topmost_open_overlay())
                .filter(|_| self.tree.overlay_text_input_leaf().is_some());
        }
        self.overlay_of_views_with_focused_leaf(self.focus.focused())
            .map(|(overlay, _)| overlay)
    }

    pub(super) fn focused_leaf_of_uncovered_overlay_of_views(
        &self,
        focused: ControlId,
    ) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.focused_leaf_of_overlay_of_views(focused)
            .filter(|_| !self.overlays_mounted.one_leaf_is_topmost(&self.tree))
    }

    pub(super) fn press_of_path_is_over(
        &self,
        path: u64,
        point: Point,
        kind: PointerKind,
    ) -> Option<bool> {
        self.open_overlays_of_views()
            .into_iter()
            .rev()
            .find_map(|overlay| overlay.press_of_path_is_over(path, point, kind))
            .or_else(|| self.tree.press_of_path_is_over(path, point, kind))
    }

    pub(super) fn view_of_path_lets_go(&self, path: u64) -> bool {
        self.tree.view_of_path_lets_go(path)
            || self
                .open_overlays_of_views()
                .into_iter()
                .any(|overlay| overlay.view_of_path_lets_go(path))
    }

    pub(super) fn offer_to_scrollers(&mut self, event: &HostEvent) -> bool {
        let mut sent = Vec::new();
        let taken = self.offer_to_the_scrollers_it_reaches(event, &mut sent);
        for action in sent {
            self.requests.send(action);
        }
        taken
    }

    fn offer_to_the_scrollers_it_reaches(
        &self,
        event: &HostEvent,
        sent: &mut Vec<Sent<A>>,
    ) -> bool {
        match &event.kind {
            HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => self
                .views_at(pointer.position)
                .offer_to_scrollers(event, sent),
            HostEventKind::Pointer(pointer) => {
                self.offer_to_the_scrollers_at_first(pointer.position, event, sent)
            }
            HostEventKind::Scroll(scroll) => self
                .views_at(scroll.position)
                .offer_to_scrollers(event, sent),
            HostEventKind::ScrollerMoved { .. } => {
                self.tree.offer_to_scrollers(event, sent)
                    || self
                        .open_overlays_of_views()
                        .into_iter()
                        .any(|overlay| overlay.offer_to_scrollers(event, sent))
            }
            _ if reaches_every_scroll_view(event) => {
                self.open_overlays_of_views().into_iter().fold(
                    self.tree.offer_to_scrollers(event, sent),
                    |taken, overlay| overlay.offer_to_scrollers(event, sent) || taken,
                )
            }
            _ => self.tree.offer_to_scrollers(event, sent),
        }
    }

    fn offer_to_the_scrollers_at_first(
        &self,
        point: Point,
        event: &HostEvent,
        sent: &mut Vec<Sent<A>>,
    ) -> bool {
        let at_point = self.views_at(point);
        at_point.offer_to_scrollers(event, sent)
            || once(&self.tree)
                .chain(self.open_overlays_of_views())
                .filter(|views| !ptr::eq(*views, at_point))
                .any(|views| views.offer_to_scrollers(event, sent))
    }

    pub(super) fn show_focus_in_overlay_of_views(&self, ring_theme: &Theme) {
        let focused = self.focus.focused();
        let may_be_in_overlay = self.focus.may_be_in_an_overlay(focused);
        if !may_be_in_overlay && !self.overlay_may_show_focus.get() {
            return;
        }
        if self.overlays_mounted.has_overlay_of_views() {
            self.tree.visit_overlays_of_views(&mut |overlay| {
                overlay.show_focus(focused, self.focus.ring_shows(), ring_theme);
            });
            self.overlay_may_show_focus.set(may_be_in_overlay);
        }
    }

    pub(super) fn drag_at(&self, point: Point) -> Option<&Drag<A>> {
        self.views_at(point).drag_at(point)
    }

    pub(super) fn views_hold_drag_of(&self, value: Animated) -> bool {
        self.tree.holds_drag_of(value)
            || self
                .open_overlays_of_views()
                .into_iter()
                .any(|overlay| overlay.holds_drag_of(value))
    }

    pub(super) fn show_views_of_hovered_row(&self, point: Option<Point>) {
        self.tree
            .show_views_of_hovered_row(point.filter(|point| !self.overlay_of_views_holds(*point)));
    }
}
