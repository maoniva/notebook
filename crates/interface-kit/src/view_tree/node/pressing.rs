use geometry::{Point, Rect};
use host_contract::{Haptic, PointerKind};
use reactive_values::Reactive;

use crate::nearest_control::nearest_control;
use crate::view_tree::node::Node;
use crate::view_tree::node::topmost_search::TopmostAt;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::{FingerPresses, MenuUnderAFinger, PressSends};

/// What a press of the pointer on a view does: the action it sends, the haptic it plays with it, and the view's held
/// value, which the press sets until the pointer lets go, when it sends its action, and where the view is.
pub struct ViewPress<'tree, A> {
    pub action: &'tree Sent<A>,
    pub haptic: Option<Haptic>,
    pub held: Reactive<bool>,
    pub sends_when: PressSends,
    pub path: u64,
    /// Whether the view takes its press now.
    pub enabled: bool,
    /// Whether the view shows it is held while the press lasts.
    pub shows_held: bool,
    /// The menu its press opens under a finger that rests on it.
    pub menu_under_a_finger: Option<MenuUnderAFinger>,
}

impl<A: Clone + 'static> Node<A> {
    /// The press of the topmost view under `point` that takes one, or for a finger on a view that gives its presses to
    /// the nearest view inside, of that view.
    pub fn press_at(&self, point: Point, kind: PointerKind) -> Option<ViewPress<'_, A>> {
        self.search_press_at(point, kind).found()
    }

    fn search_press_at(&self, point: Point, kind: PointerKind) -> TopmostAt<ViewPress<'_, A>> {
        if self.reach.is_out_of_reach() || !self.rect.contains(point) {
            return TopmostAt::Nothing;
        }
        if self.gives_a_finger_s_presses_to_the_nearest_view(kind)
            && let Some(nearest) = self.nearest_view_taking_presses(point)
        {
            return (nearest.own_press(kind)).map_or(TopmostAt::Nothing, TopmostAt::Found);
        }
        self.search_inside_and_own(
            |child| child.search_press_at(point, kind),
            || self.own_press(kind),
        )
    }

    /// Whether a pointer of `kind` at `point` is over the view at `path` as its press counts it, or `None` when that
    /// view is not in the tree or hidden. A view counts only where the views around it that clip it show it.
    pub fn press_of_path_is_over(
        &self,
        path: u64,
        point: Point,
        kind: PointerKind,
    ) -> Option<bool> {
        if self.reach.is_out_of_reach() {
            return None;
        }
        if self.path == path {
            return Some(
                self.rect
                    .overlap(self.last_walk.shown_area)
                    .is_some_and(|shown| shown.contains(point)),
            );
        }
        let over = self
            .children
            .iter()
            .find_map(|child| child.press_of_path_is_over(path, point, kind))?;
        if !self.gives_a_finger_s_presses_to_the_nearest_view(kind) {
            return Some(over);
        }
        Some(
            self.rect.contains(point)
                && self
                    .nearest_view_taking_presses(point)
                    .is_some_and(|nearest| nearest.path == path),
        )
    }

    pub(super) fn is_enabled(&self) -> bool {
        self.press_taking
            .enabled_from
            .as_ref()
            .is_none_or(|enabled| enabled())
    }

    fn own_press(&self, kind: PointerKind) -> Option<ViewPress<'_, A>> {
        self.press.as_ref().zip(self.held).map(|(press, held)| {
            let (action, sends_when) = press.sent_by(kind);
            ViewPress {
                action,
                haptic: self.press_taking.haptic,
                held,
                sends_when,
                path: self.path,
                enabled: self.is_enabled(),
                shows_held: !self.press_taking.shown_held_by_a_finger_only
                    || kind == PointerKind::Finger,
                menu_under_a_finger: (self.press_taking.menu_under_a_finger)
                    .filter(|_| kind == PointerKind::Finger),
            }
        })
    }

    fn gives_a_finger_s_presses_to_the_nearest_view(&self, kind: PointerKind) -> bool {
        kind == PointerKind::Finger
            && self.press_taking.finger_presses == FingerPresses::NearestTheFinger
    }

    fn nearest_view_taking_presses(&self, point: Point) -> Option<&Self> {
        let mut pressed = Vec::new();
        for child in &self.children {
            child.gather_views_taking_presses(&mut pressed);
        }
        let rects: Vec<Rect> = pressed.iter().map(|view| view.rect).collect();
        nearest_control(&rects, point.x).map(|nearest| pressed[nearest])
    }

    fn gather_views_taking_presses<'tree>(&'tree self, pressed: &mut Vec<&'tree Self>) {
        if self.reach.is_out_of_reach() {
            return;
        }
        if self.press.is_some() {
            pressed.push(self);
            return;
        }
        for child in &self.children {
            child.gather_views_taking_presses(pressed);
        }
    }
}
