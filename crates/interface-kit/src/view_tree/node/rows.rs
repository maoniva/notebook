use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{Haptic, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey};
use reactive_values::set_up_in_scope_for_kit;

use crate::describing::{ControlDescriptions, ControlState, PlaceInSet};
use crate::eased::{Ease, Eased};
use crate::easing::Easing;
use crate::theme::Theme;
use crate::view_tree::layer::row_path;
use crate::view_tree::leaf_context::KitRequests;
use crate::view_tree::list::{ListParts, ListSizes, RowReveal, RowSource, RowsParts};
use crate::view_tree::node::scrolling::NodeScroller;
use crate::view_tree::node::{Layouts, Mounting, Node, ParentPlace, compute_layout};
use crate::view_tree::row_swipe::RowSwiping;

/// What the view that places a list's rows keeps: where they come from and their sizes.
pub struct NodeRows<A> {
    source: Rc<dyn RowSource<A>>,
    sizes: ListSizes,
    swiping: Rc<RowSwiping>,
}

impl<A> Clone for NodeRows<A> {
    fn clone(&self) -> Self {
        Self {
            source: Rc::clone(&self.source),
            sizes: self.sizes,
            swiping: Rc::clone(&self.swiping),
        }
    }
}

impl<A> NodeRows<A> {
    pub fn new(parts: RowsParts<A>) -> Self {
        Self {
            source: parts.source,
            sizes: parts.sizes,
            swiping: parts.swiping,
        }
    }

    pub fn content_size(&self) -> Size {
        Size::new(
            0.0,
            pixels_from_f64(self.sizes.content_length(self.source.count())),
        )
    }
}

/// What a list's scroll view keeps: its rows, the app's marked and revealed rows, the row the keys are on, and a
/// reveal under way.
pub struct NodeList<A> {
    parts: ListParts<A>,
    keys_on: Cell<Option<u64>>,
    reveal: Cell<Option<Eased>>,
    last_revealed: Cell<Option<RowReveal>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyMove {
    Next,
    Previous,
    First,
    Last,
    PageDown,
    PageUp,
    Activate,
}

fn key_move(key: &KeyEvent) -> Option<KeyMove> {
    if key.modifiers != Modifiers::NONE {
        return None;
    }
    match &key.key {
        Key::Named(NamedKey::ArrowDown) => Some(KeyMove::Next),
        Key::Named(NamedKey::ArrowUp) => Some(KeyMove::Previous),
        Key::Named(NamedKey::Home) => Some(KeyMove::First),
        Key::Named(NamedKey::End) => Some(KeyMove::Last),
        Key::Named(NamedKey::PageDown) => Some(KeyMove::PageDown),
        Key::Named(NamedKey::PageUp) => Some(KeyMove::PageUp),
        Key::Named(NamedKey::Enter) => Some(KeyMove::Activate),
        Key::Character(text) if text == " " => Some(KeyMove::Activate),
        Key::Named(_) | Key::Character(_) => None,
    }
}

fn rows_from(number: f64) -> usize {
    geometry::whole_count_nearest(number)
}

fn rows_in_view(sizes: ListSizes, count: usize, rect: Rect, shown: Rect) -> Range<usize> {
    let Some(window) = rect.overlap(shown) else {
        return 0..0;
    };
    let pitch = f64::from(sizes.row_pitch());
    let first_top = f64::from(rect.origin.y + sizes.room_above);
    let top = f64::from(window.origin.y) - first_top;
    let bottom = f64::from(window.origin.y + window.size.height) - first_top;
    let first = ((top - f64::from(sizes.row_height)) / pitch).floor() + 1.0;
    let end = (bottom / pitch).ceil();
    rows_from(first.max(0.0)).min(count)..rows_from(end.max(0.0)).min(count)
}

impl<A> NodeList<A> {
    pub const fn new(parts: ListParts<A>) -> Self {
        Self {
            parts,
            keys_on: Cell::new(None),
            reveal: Cell::new(None),
            last_revealed: Cell::new(None),
        }
    }

    fn marked(&self) -> Option<u64> {
        self.parts.marked.as_ref().and_then(|marked| marked())
    }

    pub fn is_still(&self) -> bool {
        self.reveal.get().is_none() && self.parts.swiping.is_still()
    }

    /// The list's swipe of a row by a finger.
    pub fn swiping(&self) -> &RowSwiping {
        &self.parts.swiping
    }

    /// Starts following the finger of `pointer`, down on the row of `key`, as a swipe once it leans into one, when the
    /// list's rows can be swiped now.
    pub fn begin_swipe(&self, key: u64, pointer: &host_contract::PointerEvent) {
        self.parts.swiping.forget_unstarted();
        let Some(swipe) = &self.parts.swipe else {
            return;
        };
        let Some(index) = self.parts.source.index_of(key).filter(|_| (swipe.swipes)()) else {
            return;
        };
        let sizes = self.parts.sizes;
        let row = Rect::new(
            Point::new(sizes.side_inset, pixels_from_f64(sizes.row_top(index))),
            Size::new(0.0, sizes.row_height),
        );
        self.parts.swiping.begin(key, row, pointer);
    }

    /// The action a swipe of the row of `key` sends.
    pub fn swipe_action(&self, key: u64) -> Option<A> {
        self.parts
            .swipe
            .as_ref()
            .map(|swipe| (swipe.swipe.action)(key))
    }

    /// Adds the description of the picture a swipe uncovers, as text, a part of its row, in the app area, for a list
    /// whose content lies at `content_origin` there, clipped to `region`.
    pub fn describe_swipe(
        &self,
        content_origin: Point,
        region: Rect,
        descriptions: &mut ControlDescriptions,
    ) {
        let Some(shown) = self.parts.swiping.shown().get_untracked_for_kit() else {
            return;
        };
        let Some(place) = shown.picture_place() else {
            return;
        };
        let rect = Rect::new(
            Point::new(
                content_origin.x + place.origin.x,
                content_origin.y + place.origin.y,
            ),
            place.size,
        );
        descriptions.push(crate::describing::ControlDescription {
            id: crate::describing::ControlId::new("list swipe", shown.key),
            parent: Some(crate::describing::ControlId::new(
                self.parts.source.list_name(),
                shown.key,
            )),
            role: crate::describing::Role::Text,
            label: shown.label.to_owned(),
            value: None,
            rect: super::focus_and_keys::clipped_to(rect, region),
            states: crate::describing::ControlStates::NONE
                .with_if(ControlState::Destructive, shown.armed),
            place_in_set: None,
            problem: None,
        });
    }

    pub fn end_reveal(&self) {
        self.reveal.set(None);
    }

    pub fn advance(&self, time: HostTime, scroller: &NodeScroller) {
        self.parts.swiping.advance(time);
        if let Some(reveal) = self.reveal.get() {
            scroller.jump_to(reveal.value(time));
            if reveal.is_still(time) {
                self.reveal.set(None);
            }
        }
    }

    pub fn take_reveal(&self, time: HostTime, scroller: &NodeScroller, region: Size) -> bool {
        let Some(revealed) = &self.parts.revealed else {
            return false;
        };
        let revealed = revealed();
        if revealed == self.last_revealed.get() {
            return false;
        }
        let Some(asked) = revealed else {
            self.last_revealed.set(None);
            return false;
        };
        let Some(index) = self.parts.source.index_of(asked.key) else {
            return false;
        };
        if scroller.region_length(region) <= 0.0 {
            return false;
        }
        self.last_revealed.set(revealed);
        let Some(target) = self.offset_revealing(index, scroller, region) else {
            return false;
        };
        let from = self
            .reveal
            .get()
            .map_or_else(|| scroller.offset(), |reveal| reveal.value(time));
        let ease = Ease {
            millis: Theme::LIGHT.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        self.reveal
            .set(Some(Eased::start(from, target, time, ease)));
        true
    }

    fn offset_revealing(&self, index: usize, scroller: &NodeScroller, region: Size) -> Option<f64> {
        let sizes = self.parts.sizes;
        let top = sizes.row_top(index);
        let bottom = top + f64::from(sizes.row_height);
        let offset = self
            .reveal
            .get()
            .map_or_else(|| scroller.offset(), |reveal| reveal.goal());
        let height = f64::from(scroller.region_length(region));
        let band_top = offset + f64::from(sizes.room_above);
        let band_bottom = offset + height - f64::from(sizes.room_below);
        let target = if top < band_top {
            top - f64::from(sizes.room_above)
        } else if bottom > band_bottom {
            bottom - height + f64::from(sizes.room_below)
        } else {
            return None;
        };
        let content = sizes.content_length(self.parts.source.count());
        Some(target.clamp(0.0, (content - height).max(0.0)))
    }

    fn starting_row(&self, scroller: &NodeScroller) -> usize {
        let source = &self.parts.source;
        self.marked()
            .and_then(|marked| source.index_of(marked))
            .unwrap_or_else(|| {
                let sizes = self.parts.sizes;
                let below_room = scroller.offset() - f64::from(sizes.room_above);
                rows_from((below_room / f64::from(sizes.row_pitch())).ceil().max(0.0))
            })
    }

    fn rows_in_a_page(&self, region: Size) -> usize {
        let sizes = self.parts.sizes;
        let room = f64::from(region.height - sizes.room_above - sizes.room_below + sizes.row_gap);
        rows_from((room / f64::from(sizes.row_pitch())).floor())
            .saturating_sub(1)
            .max(1)
    }

    /// Takes a key that moves among the rows or presses the row the keys are on, and says whether it was its own.
    pub fn take_key(
        &self,
        key: &KeyEvent,
        scroller: &NodeScroller,
        region: Size,
        requests: &mut KitRequests<A>,
    ) -> bool {
        let Some(key_move) = key_move(key) else {
            return false;
        };
        let source = &self.parts.source;
        let count = source.count();
        if key.state == KeyState::Released || count == 0 {
            return true;
        }
        let from = self
            .keys_on
            .get()
            .and_then(|on| source.index_of(on))
            .unwrap_or_else(|| self.starting_row(scroller))
            .min(count - 1);
        let page = self.rows_in_a_page(region);
        let to = match key_move {
            KeyMove::Activate => {
                let on = source.key_at(from);
                self.keys_on.set(Some(on));
                if let Some(action) = source.press(on) {
                    requests.press(action, None);
                }
                return true;
            }
            KeyMove::Next => (from + 1).min(count - 1),
            KeyMove::Previous => from.saturating_sub(1),
            KeyMove::First => 0,
            KeyMove::Last => count - 1,
            KeyMove::PageDown => (from + page).min(count - 1),
            KeyMove::PageUp => from.saturating_sub(page),
        };
        self.keys_on.set(Some(source.key_at(to)));
        self.reveal.set(None);
        if let Some(offset) = self.offset_revealing(to, scroller, region) {
            scroller.jump_to(offset);
        }
        true
    }

    /// Adds each row's place among the rows, `Marked` for the marked row and `Focused` for the row the keys are on
    /// while the list has the focus, to the descriptions of its rows.
    pub fn describe_rows(&self, list_focused: bool, descriptions: &mut ControlDescriptions) {
        let source = &self.parts.source;
        let name = source.list_name();
        let count = source.count();
        let marked = self.marked();
        let keys_on = self.keys_on.get().filter(|_| list_focused);
        descriptions.edit(|description| {
            if description.id.control != name || description.id.part == 0 {
                return;
            }
            let key = description.id.part;
            description.place_in_set = source.index_of(key).map(|index| PlaceInSet {
                number: index + 1,
                count,
            });
            description.states = description
                .states
                .with_if(ControlState::Marked, marked == Some(key))
                .with_if(ControlState::Focused, keys_on == Some(key));
        });
    }

    pub fn keys_row(&self, list_focused: bool) -> Option<u64> {
        self.keys_on.get().filter(|_| list_focused)
    }

    pub fn menu(&self, key: u64, at: Point) -> Option<A> {
        self.parts.source.menu(key, at)
    }
}

/// The view a press at a point goes to.
pub struct PressTarget<'tree, A> {
    pub path: u64,
    pub action: &'tree A,
    pub haptic: Option<Haptic>,
    pub is_row: bool,
}

fn check_row_key<A>(list_name: &str, key: u64, placed: &[(usize, Node<A>)]) {
    assert_ne!(
        key, 0,
        "the list `{list_name}` has a row of the key 0, which is the list's own part"
    );
    assert!(
        placed.iter().all(|(_, row)| row.row_key != Some(key)),
        "the list `{list_name}` has two rows of the key {key}: a row's key must be its own"
    );
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn place_rows(&mut self, layouts: &mut Layouts, inside: ParentPlace) {
        let Some(rows) = &self.rows else {
            return;
        };
        let source = Rc::clone(&rows.source);
        let sizes = rows.sizes;
        let swiping = Rc::clone(&rows.swiping);
        let wanted = rows_in_view(sizes, source.count(), self.rect, inside.shown);
        let mounting = Mounting {
            frame_time: self.frame_time,
            host_state: inside.host_state,
        };
        let mut kept: HashMap<u64, Self> = self
            .children
            .drain(..)
            .filter_map(|row| row.row_key.map(|key| (key, row)))
            .collect();
        let mut placed = Vec::with_capacity(wanted.len());
        for index in wanted {
            let key = source.key_at(index);
            check_row_key(source.list_name(), key, &placed);
            let row = kept
                .remove(&key)
                .unwrap_or_else(|| self.mount_row(&source, index, key, mounting));
            source.write_row_data(index, key);
            placed.push((index, row));
        }
        for (key, gone) in kept {
            source.forget_row(key);
            gone.forget_layout(layouts, &mut self.removed_scroller_requests);
        }
        let size = Size::new(
            f32::mul_add(sizes.side_inset, -2.0, self.rect.size.width).max(0.0),
            sizes.row_height,
        );
        for (index, row) in &mut placed {
            let top = pixels_from_f64(sizes.row_top(*index));
            let travel = row.row_key.map_or(0.0, |key| swiping.travel_of(key));
            row.lay_out_as_root(layouts, size, mounting);
            row.read_layout(
                layouts,
                inside.moved_by(Point::new(sizes.side_inset + travel, top)),
            );
        }
        self.children = placed.into_iter().map(|(_, row)| row).collect();
    }

    fn mount_row(
        &self,
        source: &Rc<dyn RowSource<A>>,
        index: usize,
        key: u64,
        mounting: Mounting,
    ) -> Self {
        let mut view = set_up_in_scope_for_kit(self.scope, || source.set_up_row(index));
        if view.press.is_none() {
            view.press = source.press(key);
        }
        view.name = source.list_name();
        view.named_by_builder = false;
        let mut row = Self::mount(view, mounting.frame_time, row_path(self.path, key));
        row.row_key = Some(key);
        row.set_part(key);
        if let Some(state) = &mounting.host_state {
            row.follow_host(state);
        }
        row
    }

    pub(super) fn set_part(&mut self, part: u64) {
        self.part = part;
        for child in &mut self.children {
            child.set_part(part);
        }
    }

    fn lay_out_as_root(&mut self, layouts: &mut Layouts, size: Size, mounting: Mounting) {
        let id = self.update_layout_tree(layouts, mounting);
        if self.root_size != Some(size) {
            let mut style = self.style.taffy_style();
            style.size = taffy::Size {
                width: taffy::prelude::length(size.width),
                height: taffy::prelude::length(size.height),
            };
            layouts
                .set_style(id, style)
                .expect("a mounted view's layout node is in the layout tree");
            self.root_size = Some(size);
        }
        compute_layout(layouts, id, size);
    }

    fn row_at(&self, point: Point) -> Option<u64> {
        if !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.row_at(point))
            .or(self.row_key)
    }

    /// The action a secondary press at `point` sends: the topmost list's under it, for its row under it.
    pub fn menu_at(&self, point: Point) -> Option<A> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(action) = self
            .children
            .iter()
            .rev()
            .find_map(|child| child.menu_at(point))
        {
            return Some(action);
        }
        let list = self.list.as_ref()?;
        let key = self.row_at(point)?;
        list.menu(key, point)
    }

    /// The list under `point`, by its path, and its row there: the topmost list's, the innermost first.
    pub fn list_row_at(&self, point: Point) -> Option<(u64, u64)> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        if let Some(hit) = self
            .children
            .iter()
            .rev()
            .find_map(|child| child.list_row_at(point))
        {
            return Some(hit);
        }
        self.list.as_ref()?;
        Some((self.path, self.row_at(point)?))
    }

    /// The list of the path `path`.
    pub fn list_of_path(&self, path: u64) -> Option<&NodeList<A>> {
        if self.path == path {
            return self.list.as_ref();
        }
        self.children
            .iter()
            .find_map(|child| child.list_of_path(path))
    }

    /// The topmost view under `point` that takes a press: its path, its action, the haptic it plays with it, and
    /// whether it is a list's row itself.
    pub fn press_target_at(&self, point: Point) -> Option<PressTarget<'_, A>> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_target_at(point))
            .or_else(|| {
                self.press.as_ref().map(|action| PressTarget {
                    path: self.path,
                    action,
                    haptic: self.haptic_on_press,
                    is_row: self.row_key.is_some(),
                })
            })
    }

    /// Lets each list take the reveal its app asked for since it last took one, at `time`, and says whether any
    /// started.
    pub fn take_reveals(&self, time: HostTime) -> bool {
        let mut started = match (&self.list, &self.scroller) {
            (Some(list), Some(scroller)) => list.take_reveal(time, scroller, self.rect.size),
            _ => false,
        };
        for child in &self.children {
            started |= child.take_reveals(time);
        }
        started
    }

    pub(super) fn take_list_key(&self, key: &KeyEvent, requests: &mut KitRequests<A>) -> bool {
        match (&self.list, &self.scroller) {
            (Some(list), Some(scroller)) => list.take_key(key, scroller, self.rect.size, requests),
            _ => false,
        }
    }
}
