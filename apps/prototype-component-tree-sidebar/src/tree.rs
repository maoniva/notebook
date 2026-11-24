//! PROTOTYPE. A minimal component tree: a component is laid out by Taffy, draws its own items into a derived value,
//! takes pointer, scroll and key events, and reads reactive values. The tree is kept between frames.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use drawing::DisplayItem;
use geometry::{Point, Rect, Size, Vector};
use host_contract::{KeyEvent, PointerEvent, PointerPhase, ScrollEvent};
use taffy::{AvailableSpace, NodeId, Style, TaffyTree};
use text_layout::Fonts;

use crate::group::Group;
use crate::reactive::{Derived, Reactive};

/// What a component's drawing may read about itself. Each read is tracked, so a component that never asks whether
/// it is hovered never draws again when it is.
pub struct DrawContext<'a> {
    pub size: Size,
    hovered: &'a Reactive<bool>,
    focused: &'a Reactive<bool>,
}

impl DrawContext<'_> {
    pub fn hovered(&self) -> bool {
        self.hovered.get()
    }

    pub fn focused(&self) -> bool {
        self.focused.get()
    }
}

pub trait Component {
    fn name(&self) -> &'static str;

    fn style(&self) -> Style {
        Style::DEFAULT
    }

    /// The children Taffy lays out inside this component.
    fn children(&self) -> Vec<Rc<Node>> {
        Vec::new()
    }

    /// Children the component places itself, such as the rows a list shows: each is laid out by Taffy as a root of
    /// its own at the size given.
    fn placed_children(&self, _size: Size) -> Vec<(Rc<Node>, Rect)> {
        Vec::new()
    }

    /// A leaf's own size, such as a text's.
    fn measure(&self, _known: taffy::Size<Option<f32>>, _available: taffy::Size<AvailableSpace>) -> Option<Size> {
        None
    }

    /// Changes whenever what [`Component::measure`] gives may change, so the kit tells Taffy to measure again.
    fn measure_stamp(&self) -> u64 {
        0
    }

    fn clips(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        false
    }

    fn draw(&self, _cx: &DrawContext<'_>, _items: &mut Vec<DisplayItem>) {}

    fn pointer(&self, _event: &PointerEvent, _at: Point) -> bool {
        false
    }

    fn scroll(&self, _event: &ScrollEvent) -> bool {
        false
    }

    fn key(&self, _event: &KeyEvent) -> bool {
        false
    }
}

thread_local! {
    static TAFFY: RefCell<TaffyTree<Rc<dyn Component>>> = RefCell::new(TaffyTree::new());
    static REMOVED: RefCell<Vec<NodeId>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
    static DRAWS: RefCell<BTreeMap<&'static str, u64>> = const { RefCell::new(BTreeMap::new()) };
    pub static FONTS: RefCell<Fonts> = RefCell::new(Fonts::bundled());
}

/// How many components drew again, by name, since the last call.
pub fn take_draw_counts() -> BTreeMap<&'static str, u64> {
    DRAWS.with(|draws| std::mem::take(&mut *draws.borrow_mut()))
}

/// The kit's side of one component: where it is, whether it is hovered or focused, and its kept drawing.
pub struct Node {
    pub id: u64,
    pub component: Rc<dyn Component>,
    taffy: Cell<Option<NodeId>>,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    offset: Cell<Vector>,
    place: Cell<Point>,
    drawing: Derived<Rc<Vec<DisplayItem>>>,
    last_style: RefCell<Option<Style>>,
    last_children: RefCell<Vec<NodeId>>,
    last_measure_stamp: Cell<u64>,
    shown: RefCell<Vec<Rc<Self>>>,
}

impl Drop for Node {
    fn drop(&mut self) {
        if let Some(id) = self.taffy.get() {
            let _ = REMOVED.try_with(|removed| removed.borrow_mut().push(id));
        }
    }
}

impl Node {
    pub fn new(component: Rc<dyn Component>) -> Rc<Self> {
        let size = Reactive::new(Size::new(0.0, 0.0));
        let hovered = Reactive::new(false);
        let focused = Reactive::new(false);
        let drawing = {
            let (component, size, hovered, focused) = (Rc::clone(&component), size.clone(), hovered.clone(), focused.clone());
            Derived::new(component.name(), move || {
                let cx = DrawContext { size: size.get(), hovered: &hovered, focused: &focused };
                let mut items = Vec::new();
                component.draw(&cx, &mut items);
                DRAWS.with(|draws| *draws.borrow_mut().entry(component.name()).or_default() += 1);
                Rc::new(items)
            })
        };
        let id = NEXT_ID.with(|next| {
            let id = next.get();
            next.set(id + 1);
            id
        });
        Rc::new(Self {
            id,
            component,
            taffy: Cell::new(None),
            size,
            hovered,
            focused,
            offset: Cell::new(Vector::new(0.0, 0.0)),
            place: Cell::new(Point::new(0.0, 0.0)),
            drawing,
            last_style: RefCell::new(None),
            last_children: RefCell::new(Vec::new()),
            last_measure_stamp: Cell::new(0),
            shown: RefCell::new(Vec::new()),
        })
    }

    pub fn of(component: impl Component + 'static) -> Rc<Self> {
        Self::new(Rc::new(component))
    }

    /// Brings the node and the Taffy nodes under it up to date with the components, and gives its Taffy node.
    fn sync(self: &Rc<Self>, taffy: &mut TaffyTree<Rc<dyn Component>>) -> NodeId {
        let style = self.component.style();
        let id = match self.taffy.get() {
            Some(id) => id,
            None => {
                let id = taffy.new_leaf_with_context(style.clone(), Rc::clone(&self.component)).expect("taffy node");
                self.taffy.set(Some(id));
                *self.last_style.borrow_mut() = Some(style.clone());
                id
            }
        };
        if self.last_style.borrow().as_ref() != Some(&style) {
            taffy.set_style(id, style.clone()).expect("style");
            *self.last_style.borrow_mut() = Some(style);
        }
        let stamp = self.component.measure_stamp();
        if stamp != self.last_measure_stamp.get() {
            taffy.mark_dirty(id).expect("dirty");
            self.last_measure_stamp.set(stamp);
        }
        let children = self.component.children();
        let child_ids: Vec<NodeId> = children.iter().map(|child| child.sync(taffy)).collect();
        if *self.last_children.borrow() != child_ids {
            taffy.set_children(id, &child_ids).expect("children");
            *self.last_children.borrow_mut() = child_ids;
        }
        *self.shown.borrow_mut() = children;
        id
    }

    /// Reads the layout Taffy worked out back into the nodes, then lays out the children each component places.
    fn read_layout(self: &Rc<Self>, taffy: &mut TaffyTree<Rc<dyn Component>>, parent_place: Point, own_offset: Option<Vector>) {
        let id = self.taffy.get().expect("synced");
        let layout = taffy.layout(id).expect("laid out");
        let offset = own_offset.unwrap_or(Vector::new(layout.location.x, layout.location.y));
        let size = Size::new(layout.size.width, layout.size.height);
        self.size.set(size);
        self.offset.set(offset);
        let place = Point::new(parent_place.x + offset.x, parent_place.y + offset.y);
        self.place.set(place);
        let children = self.shown.borrow().clone();
        for child in &children {
            child.read_layout(taffy, place, None);
        }
        let placed = self.component.placed_children(size);
        if placed.is_empty() {
            return;
        }
        drain_removed(taffy);
        let mut shown = children;
        for (child, rect) in placed {
            let child_id = child.sync(taffy);
            compute(taffy, child_id, rect.size);
            child.read_layout(taffy, place, Some(Vector::new(rect.origin.x, rect.origin.y)));
            shown.push(child);
        }
        *self.shown.borrow_mut() = shown;
    }

    /// The node's group: its kept drawing, and its children's groups above it.
    pub fn group(&self) -> Group {
        let own = self.drawing.get();
        Group {
            offset: self.offset.get(),
            opacity: 255,
            key: Some(self.id),
            content: self.drawing.changed_at(),
            clip: self.component.clips().then(|| self.size.get_untracked()),
            own,
            children: self.shown.borrow().iter().map(|child| child.group()).collect(),
        }
    }

    fn contains(&self, point: Point) -> bool {
        Rect::new(self.place.get(), self.size.get_untracked()).contains(point)
    }

    /// The nodes under a point, the deepest first.
    fn hit(self: &Rc<Self>, point: Point, chain: &mut Vec<Rc<Self>>) {
        if !self.contains(point) {
            return;
        }
        for child in self.shown.borrow().iter().rev() {
            if child.contains(point) {
                child.hit(point, chain);
                break;
            }
        }
        chain.push(Rc::clone(self));
    }
}

fn drain_removed(taffy: &mut TaffyTree<Rc<dyn Component>>) {
    for id in REMOVED.with(|removed| std::mem::take(&mut *removed.borrow_mut())) {
        let _ = taffy.remove(id);
    }
}

fn compute(taffy: &mut TaffyTree<Rc<dyn Component>>, id: NodeId, size: Size) {
    let available = taffy::Size { width: AvailableSpace::Definite(size.width), height: AvailableSpace::Definite(size.height) };
    taffy
        .compute_layout_with_measure(id, available, |inputs, _, component, style| {
            taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |known, available| {
                let measured = component.and_then(|component| component.measure(known, available));
                measured.map_or(taffy::Size::ZERO, |size| taffy::Size { width: size.width, height: size.height })
            })
        })
        .expect("layout");
}

/// The root of a tree, with what the kit keeps about the pointer and the keyboard's focus.
pub struct Tree {
    pub root: Rc<Node>,
    hovered: RefCell<Vec<Rc<Node>>>,
    focused: RefCell<Option<Rc<Node>>>,
}

impl Tree {
    pub fn new(root: Rc<Node>) -> Self {
        Self { root, hovered: RefCell::new(Vec::new()), focused: RefCell::new(None) }
    }

    /// Lays the tree out in the app area's size.
    pub fn lay_out(&self, size: Size) {
        TAFFY.with(|taffy| {
            let taffy = &mut *taffy.borrow_mut();
            drain_removed(taffy);
            let id = self.root.sync(taffy);
            compute(taffy, id, size);
            self.root.read_layout(taffy, Point::new(0.0, 0.0), Some(Vector::new(0.0, 0.0)));
            drain_removed(taffy);
        });
    }

    pub fn taffy_node_count() -> usize {
        TAFFY.with(|taffy| taffy.borrow().total_node_count())
    }

    pub fn pointer(&self, event: &PointerEvent) -> bool {
        let mut chain = Vec::new();
        if !matches!(event.phase, PointerPhase::Leave | PointerPhase::Cancel) {
            self.root.hit(event.position, &mut chain);
        }
        self.set_hovered(&chain);
        if event.phase == PointerPhase::Down {
            self.set_focused(chain.iter().find(|node| node.component.focusable()).cloned());
        }
        chain.iter().any(|node| {
            let place = node.place.get();
            node.component.pointer(event, Point::new(event.position.x - place.x, event.position.y - place.y))
        })
    }

    pub fn scroll(&self, event: &ScrollEvent) -> bool {
        let mut chain = Vec::new();
        self.root.hit(event.position, &mut chain);
        chain.iter().any(|node| node.component.scroll(event))
    }

    pub fn key(&self, event: &KeyEvent) -> bool {
        self.focused.borrow().as_ref().is_some_and(|node| node.component.key(event))
    }

    fn set_hovered(&self, chain: &[Rc<Node>]) {
        for node in self.hovered.borrow().iter() {
            if !chain.iter().any(|now| Rc::ptr_eq(now, node)) {
                node.hovered.set(false);
            }
        }
        for node in chain {
            node.hovered.set(true);
        }
        *self.hovered.borrow_mut() = chain.to_vec();
    }

    fn set_focused(&self, node: Option<Rc<Node>>) {
        if let Some(old) = self.focused.borrow().as_ref() {
            old.focused.set(false);
        }
        if let Some(new) = &node {
            new.focused.set(true);
        }
        *self.focused.borrow_mut() = node;
    }

    pub fn frame(&self) -> Group {
        self.root.group()
    }
}
