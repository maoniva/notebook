use geometry::{Point, Rect, Size};
use host_contract::{EventOutcome, KeyEvent, ScrollEvent};

use crate::describing::{ControlDescription, ControlDescriptions, ControlId, ControlState, Role};
use crate::keyboard_focus::presses_button;
use crate::theme::Theme;
use crate::view_tree::leaf_context::{KitRequests, LeafContext};
use crate::view_tree::node::Node;
use crate::view_tree::view::DescribedFocus;

/// Where a key offered along the path to the focused view ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTaken {
    /// The focused view is not inside this view.
    NotHere,
    /// No view on the path took it.
    Ignored,
    /// The focused view took it.
    ByFocused,
    /// A view around the focused one took it.
    ByViewAround,
    /// A leaf inside the focused view that describes nothing took it, which leaves whether the focus is drawn as it was.
    ByLeafInside,
}

/// Which descriptions the kit gathers: the views' and leaves' alone, among which the keyboard's focus finds its
/// stops, or every one, the wrapped controls' too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Described {
    /// The views' and the leaves'.
    ViewsAndLeaves,
    /// The views', the leaves' and the wrapped controls'.
    Everything,
}

/// The control the kit's keyboard focus is on and whether the window has the keyboard's focus, which together say
/// which control each view's description marks `Focused`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardAndWindowFocus {
    /// The control the kit's keyboard focus is on.
    pub control: ControlId,
    /// Whether the window has the keyboard's focus.
    pub window_focused: bool,
}

impl KeyboardAndWindowFocus {
    fn control_focused_in(self, described_focus: DescribedFocus) -> Option<ControlId> {
        (self.window_focused || described_focus == DescribedFocus::WithTheKeyboardFocus)
            .then_some(self.control)
    }
}

/// The ring a view draws around the focused control it holds: around the whole view when it describes the control
/// itself, and around the control's rectangle, in the view's coordinates, when its leaf or a property describes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownFocusRing {
    /// The theme whose colour and sizes it is drawn in.
    pub theme: Theme,
    /// The rectangle it goes around, or `None` for the whole view.
    pub around: Option<Rect>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyReach {
    Focused,
    AroundFocused,
}

impl<A: Clone + 'static> Node<A> {
    /// The control a press at `point` gives the keyboard's focus, the first that its leaf describes, when the topmost
    /// view under `point` that takes the pointer is a leaf that takes the focus; none when a view over it, with a
    /// press, a hit kind or a wrapped control, takes the pointer there.
    pub fn focus_taker_at(&self, point: Point) -> Option<ControlId> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(topmost) = self
            .children
            .iter()
            .rev()
            .find(|child| child.takes_pointer_at(point))
        {
            return topmost.focus_taker_at(point);
        }
        self.leaf.as_ref().filter(|leaf| leaf.takes_focus())?;
        self.leaf_descriptions()
            .as_slice()
            .first()
            .map(|description| description.id)
    }

    /// Whether the view describes itself, so that the keyboard focus's main control is its own description.
    pub const fn is_described(&self) -> bool {
        self.description.is_some()
    }

    /// Offers `key` to this view as the focused one, for the root while the focus is on the main control and the root
    /// is not described.
    pub fn take_key_as_focused(&self, key: &KeyEvent, requests: &mut KitRequests<A>) -> bool {
        self.take_key(key, KeyReach::Focused, requests)
    }

    pub(super) fn leaf_descriptions(&self) -> ControlDescriptions {
        let mut own = ControlDescriptions::default();
        if let Some(leaf) = &self.leaf {
            leaf.describe(&mut own);
        }
        if let Some(described_from) = &self.described_from {
            own.append(described_from());
        }
        own
    }

    pub(super) fn control_id(&self) -> Option<ControlId> {
        self.description
            .as_ref()
            .map(|_| ControlId::new(self.name, self.part))
    }

    fn described_rect_of(&self, control: ControlId) -> Option<Rect> {
        if self.control_id() == Some(control) {
            return None;
        }
        self.leaf_descriptions()
            .as_slice()
            .iter()
            .find(|description| description.id == control)
            .map(|description| description.rect)
    }

    fn role_of(&self, control: ControlId) -> Option<Role> {
        if self.control_id() == Some(control) {
            return self
                .description
                .as_ref()
                .map(|description| description.role);
        }
        self.leaf_descriptions()
            .as_slice()
            .iter()
            .find(|description| description.id == control)
            .map(|description| description.role)
    }

    pub(super) fn holds_control(&self, control: ControlId) -> bool {
        self.role_of(control).is_some()
    }

    /// Marks focused the view that describes `focused`, every other view not, and shows the ring around it in
    /// `ring_theme` when `ring_shown`, unless it is a list, which draws its own ring around the row its keys are on,
    /// or a text area, whose caret shows its focus.
    pub fn show_focus(&self, focused: ControlId, ring_shown: bool, ring_theme: &Theme) {
        self.show_focus_with_keys_row(focused, ring_shown, ring_theme, None);
    }

    fn show_focus_with_keys_row(
        &self,
        focused: ControlId,
        ring_shown: bool,
        ring_theme: &Theme,
        keys_row: Option<u64>,
    ) {
        let role = self.role_of(focused);
        let keys_row = self
            .list
            .as_ref()
            .map_or(keys_row, |list| list.keys_row(role.is_some()));
        let on_keys_row = self.row_key.is_some() && self.row_key == keys_row;
        self.focused.set(role.is_some() || on_keys_row);
        let shown_here = ring_shown
            && role.is_some_and(|role| !matches!(role, Role::List | Role::TextArea))
            || on_keys_row;
        self.shown_focus_ring
            .set(shown_here.then(|| ShownFocusRing {
                theme: *ring_theme,
                around: self.described_rect_of(focused).filter(|_| !on_keys_row),
            }));
        for child in &self.children {
            child.show_focus_with_keys_row(focused, ring_shown, ring_theme, keys_row);
        }
    }

    /// Offers `key` to the view that holds `focused`, then to each view around it up to this one, until one takes it.
    pub fn offer_key(
        &self,
        focused: ControlId,
        key: &KeyEvent,
        requests: &mut KitRequests<A>,
    ) -> KeyTaken {
        let in_children = self
            .children
            .iter()
            .map(|child| child.offer_key(focused, key, requests))
            .find(|taken| *taken != KeyTaken::NotHere);
        match in_children {
            Some(KeyTaken::Ignored) => {
                if self.take_key(key, KeyReach::AroundFocused, requests) {
                    KeyTaken::ByViewAround
                } else {
                    KeyTaken::Ignored
                }
            }
            Some(taken) => taken,
            None if self.holds_control(focused) => {
                if self.key_taken_inside(key, requests) {
                    KeyTaken::ByLeafInside
                } else if self.take_described_key(focused, key, requests)
                    || self.take_key(key, KeyReach::Focused, requests)
                {
                    KeyTaken::ByFocused
                } else {
                    KeyTaken::Ignored
                }
            }
            None => KeyTaken::NotHere,
        }
    }

    fn key_taken_inside(&self, key: &KeyEvent, requests: &mut KitRequests<A>) -> bool {
        self.offer_to_leaves_inside(&mut |leaf, place| {
            leaf.key(key, &mut LeafContext::new(requests, leaf, place)) == EventOutcome::Handled
        })
    }

    fn take_described_key(
        &self,
        focused: ControlId,
        key: &KeyEvent,
        requests: &mut KitRequests<A>,
    ) -> bool {
        let Some(on_key) = &self.on_described_key else {
            return false;
        };
        let Some(described_from) = &self.described_from else {
            return false;
        };
        let described = described_from();
        let action = described
            .as_slice()
            .iter()
            .find(|description| description.id == focused)
            .and_then(|description| on_key(description, key));
        action.is_some_and(|action| {
            requests.send(action);
            true
        })
    }

    fn take_key(&self, key: &KeyEvent, reach: KeyReach, requests: &mut KitRequests<A>) -> bool {
        if self.take_list_key(key, requests) {
            return true;
        }
        if let Some(leaf) = &self.leaf
            && leaf.key(key, &mut LeafContext::new(requests, leaf, self.drawn_place))
                == EventOutcome::Handled
        {
            return true;
        }
        if let Some(action) = self.on_key.as_ref().and_then(|on_key| on_key(key)) {
            requests.send(action);
            return true;
        }
        if reach == KeyReach::Focused
            && presses_button(key)
            && self.is_enabled()
            && let Some(press) = &self.press
        {
            requests.press(press.action.clone(), self.press_taking.haptic);
            return true;
        }
        false
    }

    /// Offers `scroll` to the topmost leaf under its point that takes it, in that leaf's own coordinates.
    pub fn scroll_at(&self, scroll: &ScrollEvent, requests: &mut KitRequests<A>) -> bool {
        if !self.rect.contains(scroll.position) {
            return false;
        }
        if self
            .children
            .iter()
            .rev()
            .any(|child| child.scroll_at(scroll, requests))
        {
            return true;
        }
        let Some(leaf) = &self.leaf else {
            return false;
        };
        let own_scroll = ScrollEvent {
            position: self.in_own_coordinates(scroll.position),
            ..*scroll
        };
        leaf.scroll(
            &own_scroll,
            &mut LeafContext::new(requests, leaf, self.drawn_place),
        ) == EventOutcome::Handled
    }

    fn children_in_described_order(&self) -> impl Iterator<Item = &Self> {
        let first = |child: &&Self| child.described_place.before_siblings;
        let after = |child: &&Self| !child.described_place.before_siblings;
        self.children
            .iter()
            .filter(first)
            .chain(self.children.iter().filter(after))
    }

    fn describe_own(
        &self,
        parent: Option<ControlId>,
        own_focused: Option<ControlId>,
        descriptions: &mut ControlDescriptions,
    ) {
        let place = self.drawn_place;
        let (Some(description), Some(id)) = (&self.description, self.control_id()) else {
            return;
        };
        let mut rect = Rect::new(place, self.rect.size);
        if description.where_shown {
            let Some(shown) = rect.overlap(self.shown_area) else {
                return;
            };
            rect = shown;
        }
        let states = description
            .states_from
            .as_ref()
            .map_or(description.states, |states| {
                states().union(description.states)
            });
        descriptions.push(ControlDescription {
            id,
            parent,
            role: description.role,
            label: (description.label)(),
            value: description.value.as_ref().map(|value| value()),
            rect,
            states: states
                .with_if(ControlState::Focused, Some(id) == own_focused)
                .with_if(ControlState::Disabled, !self.is_enabled()),
            place_in_set: (description.place_in_set_from.as_ref()).and_then(|place| place()),
            problem: None,
        });
    }

    /// Adds the descriptions of this view and every view inside it, in tree order but for views described before
    /// their siblings, each a part of the nearest described view around it, with the wrapped controls' for
    /// [`Described::Everything`].
    pub fn describe(
        &self,
        parent: Option<ControlId>,
        focused: KeyboardAndWindowFocus,
        described: Described,
        descriptions: &mut ControlDescriptions,
    ) {
        if self.is_hidden() {
            return;
        }
        let place = self.drawn_place;
        let own_id = self.control_id();
        let parent = self.described_place.group.or(parent);
        let own_focused = focused.control_focused_in(self.described_focus);
        self.describe_own(parent, own_focused, descriptions);
        let parent_inside = own_id.or(parent);
        for overlay in &self.overlays {
            overlay.set_described_parent(parent_inside);
        }
        descriptions.append_from_leaf(self.leaf_descriptions(), place, parent_inside, own_focused);
        if described == Described::Everything
            && let Some(wrapped) = &self.wrapped
        {
            let mut own = ControlDescriptions::default();
            wrapped.describe(&mut own);
            descriptions.append_moved(own, place);
        }
        if !self.clips_children() {
            for child in self.children_in_described_order() {
                child.describe(parent_inside, focused, described, descriptions);
            }
            return;
        }
        let mut inside = ControlDescriptions::default();
        for child in self.children_in_described_order() {
            child.describe(parent_inside, focused, described, &mut inside);
        }
        let region = Rect::new(place, self.rect.size);
        inside.edit(|description| description.rect = clipped_to(description.rect, region));
        if let Some(list) = &self.list {
            list.describe_rows(own_id == Some(focused.control), &mut inside);
            if let Some(scroller) = &self.scroller {
                let content_origin = Point::new(
                    place.x,
                    place.y - geometry::pixels_from_f64(scroller.offset()),
                );
                list.describe_swipe(content_origin, region, &mut inside);
            }
        }
        descriptions.append(inside);
    }
}

pub(super) fn clipped_to(rect: Rect, region: Rect) -> Rect {
    let left = region.origin.x;
    let right = left + region.size.width;
    let top = region.origin.y;
    let bottom = top + region.size.height;
    let start = Point::new(
        rect.origin.x.clamp(left, right),
        rect.origin.y.clamp(top, bottom),
    );
    let end = Point::new(
        (rect.origin.x + rect.size.width).clamp(left, right),
        (rect.origin.y + rect.size.height).clamp(top, bottom),
    );
    Rect::new(start, Size::new(end.x - start.x, end.y - start.y))
}
