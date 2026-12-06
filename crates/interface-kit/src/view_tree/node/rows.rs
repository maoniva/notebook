use std::cell::Cell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::{HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey};
use reactive_values::set_up_in_scope_for_kit;

use crate::describing::{ControlDescriptions, ControlState, PlaceInSet};
use crate::eased::{Ease, Eased};
use crate::easing::Easing;
use crate::theme::Theme;
use crate::view_tree::layer::row_path;
use crate::view_tree::leaf_context::KitRequests;
use crate::view_tree::list::{ListParts, ListSizes, RowReveal, RowSource, RowsParts};
use crate::view_tree::node::scrolling::NodeScroller;
use crate::view_tree::node::{Layouts, Node, compute_layout};

/// What the view that places a list's rows keeps: where they come from and their sizes.
pub struct NodeRows<A> {
    source: Rc<dyn RowSource<A>>,
    sizes: ListSizes,
}

impl<A> Clone for NodeRows<A> {
    fn clone(&self) -> Self {
        Self {
            source: Rc::clone(&self.source),
            sizes: self.sizes,
        }
    }
}

impl<A> NodeRows<A> {
    pub fn new(parts: RowsParts<A>) -> Self {
        Self {
            source: parts.source,
            sizes: parts.sizes,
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

/// The rows any part of which lies in `shown`, of `count` rows placed from the top of `rect`.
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
        self.reveal.get().is_none()
    }

    pub fn end_reveal(&self) {
        self.reveal.set(None);
    }

    pub fn advance(&self, time: HostTime, scroller: &NodeScroller) {
        if let Some(reveal) = self.reveal.get() {
            scroller.jump_to(reveal.value(time));
            if reveal.is_still(time) {
                self.reveal.set(None);
            }
        }
    }

    pub fn take_reveal(&self, time: HostTime, scroller: &NodeScroller, region: Size) {
        let Some(revealed) = &self.parts.revealed else {
            return;
        };
        let revealed = revealed();
        if revealed == self.last_revealed.replace(revealed) {
            return;
        }
        let Some(index) = revealed.and_then(|revealed| self.parts.source.index_of(revealed.key))
        else {
            return;
        };
        let Some(target) = self.offset_revealing(index, scroller, region) else {
            return;
        };
        let from = self
            .reveal
            .get()
            .map_or_else(|| scroller.offset(), |reveal| reveal.value(time));
        let ease = Ease {
            millis: Theme::LIGHT.list_reveal_millis,
            easing: Easing::CubicOut,
        };
        self.reveal.set(Some(Eased::start(from, target, time, ease)));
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
        (scroller, region): (&NodeScroller, Size),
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
            description.place_in_set = source
                .index_of(key)
                .map(|index| PlaceInSet {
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

impl<A: Clone + 'static> Node<A> {
    /// Mounts the rows that show in `shown` and lets go of the rest, writes each row's data, and lays each out at the
    /// list's width less its sides and the row height, below the room above the first.
    pub(super) fn place_rows(&mut self, layouts: &mut Layouts, shown: Rect, children_in_layer: Point) {
        let Some(rows) = &self.rows else {
            return;
        };
        let source = Rc::clone(&rows.source);
        let sizes = rows.sizes;
        let wanted = rows_in_view(sizes, source.count(), self.rect, shown);
        let mut kept: HashMap<u64, Self> = self
            .children
            .drain(..)
            .filter_map(|row| row.row_key.map(|key| (key, row)))
            .collect();
        let mut placed = Vec::with_capacity(wanted.len());
        for index in wanted {
            let key = source.key_at(index);
            let row = kept
                .remove(&key)
                .unwrap_or_else(|| self.mount_row(&source, index, key));
            source.write_row_data(index, key);
            placed.push((index, row));
        }
        for (key, gone) in kept {
            source.forget_row(key);
            gone.forget_layout(layouts);
        }
        let size = Size::new(
            f32::mul_add(sizes.side_inset, -2.0, self.rect.size.width).max(0.0),
            sizes.row_height,
        );
        let origin = self.rect.origin;
        for (index, row) in &mut placed {
            let top = pixels_from_f64(sizes.row_top(*index));
            row.lay_out_as_root(layouts, size);
            row.read_layout(
                layouts,
                Point::new(origin.x + sizes.side_inset, origin.y + top),
                Point::new(
                    children_in_layer.x + sizes.side_inset,
                    children_in_layer.y + top,
                ),
                shown,
            );
        }
        self.children = placed.into_iter().map(|(_, row)| row).collect();
    }

    fn mount_row(&self, source: &Rc<dyn RowSource<A>>, index: usize, key: u64) -> Self {
        let mut view = set_up_in_scope_for_kit(self.scope, || source.set_up_row(index));
        if view.press.is_none() {
            view.press = source.press(key);
        }
        view.name = source.list_name();
        view.named_by_builder = false;
        let mut row = Self::mount(view, self.frame_time, row_path(self.path, key));
        row.row_key = Some(key);
        row.set_part(key);
        row
    }

    fn set_part(&mut self, part: u64) {
        self.part = part;
        for child in &mut self.children {
            child.set_part(part);
        }
    }

    fn lay_out_as_root(&mut self, layouts: &mut Layouts, size: Size) {
        let id = self.update_layout_tree(layouts, self.frame_time);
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

    /// The key of the list's row under `point`, the innermost one.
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

    /// Lets each list take the reveal its app asked for since the last event, at `time`.
    pub fn take_reveals(&self, time: HostTime) {
        if let (Some(list), Some(scroller)) = (&self.list, &self.scroller) {
            list.take_reveal(time, scroller, self.rect.size);
        }
        for child in &self.children {
            child.take_reveals(time);
        }
    }

    pub(super) fn take_list_key(&self, key: &KeyEvent, requests: &mut KitRequests<A>) -> bool {
        match (&self.list, &self.scroller) {
            (Some(list), Some(scroller)) => {
                list.take_key(key, (scroller, self.rect.size), requests)
            }
            _ => false,
        }
    }
}
