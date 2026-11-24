//! PROTOTYPE. The kit for screens written as functions: a screen runs once and returns pieces with what they show
//! and what they do attached. The kit mounts the pieces into a tree it keeps between frames, lays it out with Taffy
//! behind a style type of its own, keeps each piece's drawing as a derived value, routes events and emits groups.
//!
//! True leaves (text, the search field, the list of rows by key) are written once here, each behind the kit's private
//! `Leaf` trait. Screen code never implements a trait.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{Key, KeyEvent, KeyState, NamedKey, PointerEvent, PointerPhase, ScrollDelta, ScrollEvent};
use taffy::{AvailableSpace, NodeId, TaffyTree};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::graph::{self, Derived, Reactive, Readable, Reads, Scope, ScopeGuard};
use crate::group::Group;

thread_local! {
    pub static FONTS: RefCell<Fonts> = RefCell::new(Fonts::bundled());
    static REMOVED: RefCell<Vec<NodeId>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
    static DRAWS: RefCell<std::collections::BTreeMap<&'static str, u64>> = const { RefCell::new(std::collections::BTreeMap::new()) };
}

pub fn take_draw_counts() -> std::collections::BTreeMap<&'static str, u64> {
    DRAWS.with(|draws| std::mem::take(&mut *draws.borrow_mut()))
}

// --- The kit's style ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Auto,
    Px(f32),
    Fill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Insets {
    pub const ZERO: Self = Self { left: 0.0, right: 0.0, top: 0.0, bottom: 0.0 };

    pub const fn sides(horizontal: f32, vertical: f32) -> Self {
        Self { left: horizontal, right: horizontal, top: vertical, bottom: vertical }
    }
}

/// How a piece is laid out and how its fill is drawn. No Taffy type shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub width: Length,
    pub height: Length,
    pub padding: Insets,
    pub gap: f32,
    pub grow: f32,
    pub shrink: f32,
    pub centre_along: bool,
    pub may_shrink_to_nothing: bool,
    pub fill_inset: Insets,
    pub corner_radius: f32,
}

impl Style {
    pub const DEFAULT: Self = Self {
        width: Length::Auto,
        height: Length::Auto,
        padding: Insets::ZERO,
        gap: 0.0,
        grow: 0.0,
        shrink: 1.0,
        centre_along: false,
        may_shrink_to_nothing: false,
        fill_inset: Insets::ZERO,
        corner_radius: 0.0,
    };

    fn taffy(&self, column: bool) -> taffy::Style {
        use taffy::prelude::{auto, length, percent};
        let dimension = |length_of: Length| match length_of {
            Length::Auto => auto(),
            Length::Px(px) => length(px),
            Length::Fill => percent(1.0),
        };
        let min = if self.may_shrink_to_nothing { length(0.0) } else { auto() };
        let mut style = taffy::Style {
            flex_direction: if column { taffy::FlexDirection::Column } else { taffy::FlexDirection::Row },
            size: taffy::Size { width: dimension(self.width), height: dimension(self.height) },
            min_size: if column { taffy::Size { width: auto(), height: min } } else { taffy::Size { width: min, height: auto() } },
            padding: taffy::Rect {
                left: length(self.padding.left),
                right: length(self.padding.right),
                top: length(self.padding.top),
                bottom: length(self.padding.bottom),
            },
            gap: taffy::Size { width: length(self.gap), height: length(self.gap) },
            flex_grow: self.grow,
            flex_shrink: self.shrink,
            ..taffy::Style::DEFAULT
        };
        if self.centre_along {
            style.justify_content = taffy::JustifyContent::CENTER;
        }
        style
    }
}

// --- Pieces --------------------------------------------------------------------------------------------------------

/// What drawing may read about the piece. Each read is tracked.
#[derive(Clone, Copy)]
pub struct DrawContext {
    pub size: Size,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    fill_inset: Insets,
    corner_radius: f32,
}

impl DrawContext {
    pub fn hovered(&self) -> bool {
        self.hovered.get()
    }

    pub fn focused(&self) -> bool {
        self.focused.get()
    }
}

type Look = Box<dyn Fn(&DrawContext, &mut Vec<DisplayItem>)>;

enum Press<A> {
    Action(A),
    With(Box<dyn Fn() -> A>),
}

/// What a leaf does that a plain piece does not. Written only inside the kit.
trait Leaf<A> {
    fn measure(&self) -> Option<Size> {
        None
    }
    fn draw(&self, _cx: &DrawContext, _items: &mut Vec<DisplayItem>) {}
    fn placed_children(&self, _size: Size) -> Vec<(Rc<Node<A>>, Rect)> {
        Vec::new()
    }
    fn scroll(&self, _event: &ScrollEvent) -> bool {
        false
    }
    fn key(&self, _event: &KeyEvent) -> Option<A> {
        None
    }
    fn focusable(&self) -> bool {
        false
    }
}

/// A piece of a screen, before the kit mounts it.
pub struct Piece<A: 'static> {
    name: &'static str,
    column: bool,
    style: Style,
    children: Vec<Self>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    looks: Vec<Look>,
    press: Option<Press<A>>,
    clips: bool,
    owner: Scope,
    guard: Option<ScopeGuard>,
}

impl<A: Clone + 'static> Piece<A> {
    fn new(name: &'static str, column: bool, children: Vec<Self>) -> Self {
        Self {
            name,
            column,
            style: Style::DEFAULT,
            children,
            leaf: None,
            looks: Vec::new(),
            press: None,
            clips: false,
            owner: Scope::current(),
            guard: None,
        }
    }

    fn leaf(name: &'static str, leaf: Rc<dyn Leaf<A>>) -> Self {
        let mut piece = Self::new(name, false, Vec::new());
        piece.leaf = Some(leaf);
        piece
    }

    #[must_use]
    pub const fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    #[must_use]
    pub const fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub const fn clipped(mut self) -> Self {
        self.clips = true;
        self
    }

    /// A fill worked out by a plain function from one value and whether the piece is hovered.
    #[must_use]
    pub fn fill_from<T: 'static>(mut self, source: impl Readable<T>, fill: fn(&T, &DrawContext) -> Option<Colour>) -> Self {
        self.looks.push(Box::new(move |cx, items| {
            if let Some(colour) = source.with(|value| fill(value, cx)) {
                let inset = cx.fill_inset;
                let rect = Rect::new(
                    Point::new(inset.left, inset.top),
                    Size::new(cx.size.width - inset.left - inset.right, cx.size.height - inset.top - inset.bottom),
                );
                items.push(DisplayItem::FillRoundedRect { rect, corner_radius: cx.corner_radius, colour });
            }
        }));
        self
    }

    /// Drawing that reads nothing but the piece's size.
    #[must_use]
    pub fn draw(mut self, draw: fn(&DrawContext, &mut Vec<DisplayItem>)) -> Self {
        self.looks.push(Box::new(draw));
        self
    }

    /// Drawing worked out by a plain function from one value.
    #[must_use]
    pub fn draw_from<T: 'static>(mut self, source: impl Readable<T>, draw: fn(&T, &DrawContext, &mut Vec<DisplayItem>)) -> Self {
        self.looks.push(Box::new(move |cx, items| source.with(|value| draw(value, cx, items))));
        self
    }

    /// The action a press sends, known when the piece is made.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(Press::Action(action));
        self
    }

    /// An action worked out when the press comes.
    #[must_use]
    pub fn on_press_with(mut self, action: impl Fn() -> A + 'static) -> Self {
        self.press = Some(Press::With(Box::new(action)));
        self
    }

    fn mount(self) -> Rc<Node<A>> {
        let Self { name, column, style, children, leaf, looks, press, clips, owner, guard } = self;
        let children: Vec<_> = children.into_iter().map(Self::mount).collect();
        let (size, hovered, focused, drawing) = owner.run(|| {
            let size = Reactive::new_in_kit("piece size", Size::new(0.0, 0.0));
            let hovered = Reactive::new_in_kit("piece hovered", false);
            let focused = Reactive::new_in_kit("piece focused", false);
            let leaf = leaf.clone();
            let drawing = Derived::new_in_kit(name, move || {
                let cx = DrawContext { size: size.get(), hovered, focused, fill_inset: style.fill_inset, corner_radius: style.corner_radius };
                let mut items = Vec::new();
                for look in &looks {
                    look(&cx, &mut items);
                }
                if let Some(leaf) = &leaf {
                    leaf.draw(&cx, &mut items);
                }
                DRAWS.with(|draws| *draws.borrow_mut().entry(name).or_default() += 1);
                Rc::new(items)
            });
            (size, hovered, focused, drawing)
        });
        let focusable = leaf.as_ref().is_some_and(|leaf| leaf.focusable());
        Rc::new(Node {
            id: NEXT_ID.with(|next| next.replace(next.get() + 1)),
            name,
            taffy_style: style.taffy(column),
            leaf: leaf.map(|leaf| Rc::new(LeafSlot { leaf, reads: RefCell::new(Reads::default()), measured_at: Cell::new(0) })),
            children,
            press,
            focusable,
            clips,
            taffy: Cell::new(None),
            size,
            hovered,
            focused,
            drawing,
            offset: Cell::new(Vector::new(0.0, 0.0)),
            place: Cell::new(Point::new(0.0, 0.0)),
            last_children: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
            _guard: guard,
        })
    }
}

/// Children of a row or a column: a tuple of pieces or a list of them.
pub trait Pieces<A: 'static> {
    fn into_pieces(self) -> Vec<Piece<A>>;
}

impl<A: 'static> Pieces<A> for Vec<Piece<A>> {
    fn into_pieces(self) -> Vec<Piece<A>> {
        self
    }
}

impl<A: 'static> Pieces<A> for (Piece<A>, Piece<A>) {
    fn into_pieces(self) -> Vec<Piece<A>> {
        vec![self.0, self.1]
    }
}

impl<A: 'static> Pieces<A> for (Piece<A>, Piece<A>, Piece<A>) {
    fn into_pieces(self) -> Vec<Piece<A>> {
        vec![self.0, self.1, self.2]
    }
}

pub fn column<A: Clone + 'static>(children: impl Pieces<A>) -> Piece<A> {
    Piece::new("column", true, children.into_pieces())
}

pub fn row<A: Clone + 'static>(children: impl Pieces<A>) -> Piece<A> {
    Piece::new("row", false, children.into_pieces())
}

/// Sets up a component with the plain function `make`, given `props`, in a scope of its own, which the piece owns.
pub fn component<A: Clone + 'static, P: Props>(name: &'static str, props: P, make: fn(P) -> Piece<A>) -> Piece<A> {
    let (piece, guard) = graph::scope(name, || graph::setting_up(|| make(props)));
    let mut piece = piece.named(name);
    piece.guard = Some(guard);
    piece
}

// --- The kept tree -------------------------------------------------------------------------------------------------

struct LeafSlot<A: 'static> {
    leaf: Rc<dyn Leaf<A>>,
    reads: RefCell<Reads>,
    measured_at: Cell<u64>,
}

/// The kit's side of one mounted piece.
pub struct Node<A: 'static> {
    id: u64,
    name: &'static str,
    taffy_style: taffy::Style,
    leaf: Option<Rc<LeafSlot<A>>>,
    children: Vec<Rc<Self>>,
    press: Option<Press<A>>,
    focusable: bool,
    clips: bool,
    taffy: Cell<Option<NodeId>>,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    drawing: Derived<Rc<Vec<DisplayItem>>>,
    offset: Cell<Vector>,
    place: Cell<Point>,
    last_children: RefCell<Vec<NodeId>>,
    shown: RefCell<Vec<Rc<Self>>>,
    _guard: Option<ScopeGuard>,
}

impl<A> Drop for Node<A> {
    fn drop(&mut self) {
        if let Some(id) = self.taffy.get() {
            let _ = REMOVED.try_with(|removed| removed.borrow_mut().push(id));
        }
    }
}

type Taffy<A> = TaffyTree<Rc<LeafSlot<A>>>;

impl<A: Clone + 'static> Node<A> {
    fn sync(self: &Rc<Self>, taffy: &mut Taffy<A>) -> NodeId {
        let id = match self.taffy.get() {
            Some(id) => id,
            None => {
                let id = match &self.leaf {
                    Some(slot) => taffy.new_leaf_with_context(self.taffy_style.clone(), Rc::clone(slot)),
                    None => taffy.new_leaf(self.taffy_style.clone()),
                }
                .expect("taffy node");
                self.taffy.set(Some(id));
                id
            }
        };
        if let Some(slot) = &self.leaf
            && slot.reads.borrow().changed_since(slot.measured_at.get())
        {
            taffy.mark_dirty(id).expect("dirty");
        }
        let child_ids: Vec<NodeId> = self.children.iter().map(|child| child.sync(taffy)).collect();
        if *self.last_children.borrow() != child_ids {
            taffy.set_children(id, &child_ids).expect("children");
            *self.last_children.borrow_mut() = child_ids;
        }
        self.shown.borrow_mut().clone_from(&self.children);
        id
    }

    fn read_layout(self: &Rc<Self>, taffy: &mut Taffy<A>, parent_place: Point, own_offset: Option<Vector>) {
        let id = self.taffy.get().expect("synced");
        let layout = taffy.layout(id).expect("laid out");
        let offset = own_offset.unwrap_or(Vector::new(layout.location.x, layout.location.y));
        let size = Size::new(layout.size.width, layout.size.height);
        self.size.set(size);
        self.offset.set(offset);
        let place = Point::new(parent_place.x + offset.x, parent_place.y + offset.y);
        self.place.set(place);
        for child in &self.children {
            child.read_layout(taffy, place, None);
        }
        let Some(slot) = &self.leaf else { return };
        let placed = slot.leaf.placed_children(size);
        if placed.is_empty() {
            return;
        }
        drain_removed(taffy);
        let mut shown = self.children.clone();
        for (child, rect) in placed {
            let child_id = child.sync(taffy);
            compute(taffy, child_id, rect.size);
            child.read_layout(taffy, place, Some(Vector::new(rect.origin.x, rect.origin.y)));
            shown.push(child);
        }
        *self.shown.borrow_mut() = shown;
    }

    fn group(&self) -> Group {
        Group {
            offset: self.offset.get(),
            opacity: 255,
            key: Some(self.id),
            content: self.drawing.changed_at(),
            clip: self.clips.then(|| self.size.get_untracked()),
            own: self.drawing.get(),
            children: self.shown.borrow().iter().map(|child| child.group()).collect(),
        }
    }

    fn contains(&self, point: Point) -> bool {
        Rect::new(self.place.get(), self.size.get_untracked()).contains(point)
    }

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

fn drain_removed<A>(taffy: &mut Taffy<A>) {
    for id in REMOVED.with(|removed| std::mem::take(&mut *removed.borrow_mut())) {
        let _ = taffy.remove(id);
    }
}

fn compute<A: 'static>(taffy: &mut Taffy<A>, id: NodeId, size: Size) {
    let available = taffy::Size { width: AvailableSpace::Definite(size.width), height: AvailableSpace::Definite(size.height) };
    taffy
        .compute_layout_with_measure(id, available, |inputs, _, slot, style| {
            taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| {
                let Some(slot) = slot else { return taffy::Size::ZERO };
                let (measured, reads) = graph::run_recording(|| slot.leaf.measure());
                *slot.reads.borrow_mut() = reads;
                slot.measured_at.set(graph::revision());
                measured.map_or(taffy::Size::ZERO, |size| taffy::Size { width: size.width, height: size.height })
            })
        })
        .expect("layout");
}

/// A mounted screen, with what the kit keeps about the pointer, the focus and the actions sent.
pub struct Tree<A: Send + 'static> {
    root: Rc<Node<A>>,
    taffy: RefCell<Taffy<A>>,
    hovered: RefCell<Vec<Rc<Node<A>>>>,
    focused: RefCell<Option<Rc<Node<A>>>>,
    actions: RefCell<Vec<A>>,
}

impl<A: Clone + Send + 'static> Tree<A> {
    pub fn new(make_root: impl FnOnce() -> Piece<A>) -> Self {
        Self {
            root: graph::setting_up(|| make_root().mount()),
            taffy: RefCell::new(TaffyTree::new()),
            hovered: RefCell::new(Vec::new()),
            focused: RefCell::new(None),
            actions: RefCell::new(Vec::new()),
        }
    }

    pub fn take_actions(&self) -> Vec<A> {
        std::mem::take(&mut *self.actions.borrow_mut())
    }

    pub fn lay_out(&self, size: Size) {
        let taffy = &mut *self.taffy.borrow_mut();
        drain_removed(taffy);
        let id = self.root.sync(taffy);
        compute(taffy, id, size);
        self.root.read_layout(taffy, Point::new(0.0, 0.0), Some(Vector::new(0.0, 0.0)));
        drain_removed(taffy);
    }

    pub fn taffy_node_count(&self) -> usize {
        self.taffy.borrow().total_node_count()
    }

    pub fn frame(&self) -> Group {
        self.root.group()
    }

    pub fn pointer(&self, event: &PointerEvent) -> bool {
        let mut chain = Vec::new();
        if !matches!(event.phase, PointerPhase::Leave | PointerPhase::Cancel) {
            self.root.hit(event.position, &mut chain);
        }
        self.set_hovered(&chain);
        if event.phase != PointerPhase::Down {
            return false;
        }
        self.set_focused(chain.iter().find(|node| node.focusable).cloned());
        let action = chain.iter().find_map(|node| match &node.press {
            Some(Press::Action(action)) => Some(action.clone()),
            Some(Press::With(action)) => Some(action()),
            None => None,
        });
        let handled = action.is_some() || chain.iter().any(|node| node.focusable);
        self.actions.borrow_mut().extend(action);
        handled
    }

    pub fn scroll(&self, event: &ScrollEvent) -> bool {
        let mut chain = Vec::new();
        self.root.hit(event.position, &mut chain);
        chain.iter().any(|node| node.leaf.as_ref().is_some_and(|slot| slot.leaf.scroll(event)))
    }

    pub fn key(&self, event: &KeyEvent) -> bool {
        let action = self.focused.borrow().as_ref().and_then(|node| node.leaf.as_ref().and_then(|slot| slot.leaf.key(event)));
        let handled = action.is_some();
        self.actions.borrow_mut().extend(action);
        handled
    }

    fn set_hovered(&self, chain: &[Rc<Node<A>>]) {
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

    fn set_focused(&self, node: Option<Rc<Node<A>>>) {
        if let Some(old) = self.focused.borrow().as_ref() {
            old.focused.set(false);
        }
        if let Some(new) = &node {
            new.focused.set(true);
        }
        *self.focused.borrow_mut() = node;
    }
}

// --- Leaves --------------------------------------------------------------------------------------------------------

fn lay_out_line(text: &str, style: ParagraphStyle) -> Rc<ParagraphLayout> {
    Rc::new(FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain(text, style), u16::MAX)))
}

/// Draws one line of text centred across `width`, for drawing that shows a fixed label.
pub fn draw_label_centred(items: &mut Vec<DisplayItem>, label: &str, style: ParagraphStyle, ink: Colour, width: f32, top: f32) {
    let layout = lay_out_line(label, style);
    let mut list = DisplayList::new();
    let left = ((width - layout.width()) / 2.0).round();
    layout.draw(Point::new(left, top), TextColours { ink, highlight: ink }, &mut list);
    items.extend(list.items().iter().cloned());
}

struct TextLeaf {
    laid_out: Derived<Rc<ParagraphLayout>>,
    ink: Colour,
}

impl<A> Leaf<A> for TextLeaf {
    fn measure(&self) -> Option<Size> {
        self.laid_out.with(|layout| Some(Size::new(layout.width().ceil(), layout.height() as f32)))
    }

    fn draw(&self, _: &DrawContext, items: &mut Vec<DisplayItem>) {
        let mut list = DisplayList::new();
        self.laid_out.with(|layout| layout.draw(Point::new(0.0, 0.0), TextColours { ink: self.ink, highlight: self.ink }, &mut list));
        items.extend(list.items().iter().cloned());
    }
}

/// One line of text that shows a value as it is, measured again only when its text changes.
pub fn text<A: Clone + 'static>(style: ParagraphStyle, ink: Colour, shown: impl Readable<String>) -> Piece<A> {
    let laid_out = Derived::new_in_kit("text layout", move || shown.with(|text| lay_out_line(text, style)));
    Piece::leaf("text", Rc::new(TextLeaf { laid_out, ink }))
        .style(Style { shrink: 1.0, may_shrink_to_nothing: true, ..Style::DEFAULT })
        .clipped()
}

/// What a search field reports: the edits a person made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Insert(String),
    DeleteBack,
    Clear,
}

/// The colours of a search field.
#[derive(Clone, Copy, Debug)]
pub struct FieldColours {
    pub fill: Colour,
    pub ink: Colour,
    pub placeholder: Colour,
}

struct SearchFieldLeaf<A, S> {
    text: S,
    laid_out: Derived<Rc<ParagraphLayout>>,
    style: ParagraphStyle,
    colours: FieldColours,
    on_edit: fn(Edit) -> A,
}

impl<A, S: Readable<String>> Leaf<A> for SearchFieldLeaf<A, S> {
    fn focusable(&self) -> bool {
        true
    }

    fn draw(&self, cx: &DrawContext, items: &mut Vec<DisplayItem>) {
        let rect = Rect::new(Point::new(0.0, 0.0), cx.size);
        items.push(DisplayItem::FillRoundedRect { rect, corner_radius: 6.0, colour: self.colours.fill });
        let empty = self.text.with(String::is_empty);
        let ink = if empty { self.colours.placeholder } else { self.colours.ink };
        let line_height = f32::from(self.style.line_height);
        let top = ((cx.size.height - line_height) / 2.0).round();
        let mut list = DisplayList::new();
        let width = self.laid_out.with(|layout| {
            layout.draw(Point::new(10.0, top), TextColours { ink, highlight: ink }, &mut list);
            layout.width()
        });
        items.extend(list.items().iter().cloned());
        if cx.focused() {
            let caret_left = if empty { 10.0 } else { (10.0 + width).round() };
            let caret = Rect::new(Point::new(caret_left, top), Size::new(1.0, line_height));
            items.push(DisplayItem::FillRect { rect: caret, colour: self.colours.ink });
        }
    }

    fn key(&self, event: &KeyEvent) -> Option<A> {
        if event.state != KeyState::Pressed {
            return None;
        }
        let edit = match (&event.key, &event.text) {
            (Key::Named(NamedKey::Backspace), _) => Edit::DeleteBack,
            (Key::Named(NamedKey::Escape), _) => Edit::Clear,
            (_, Some(text)) if !text.chars().any(char::is_control) => Edit::Insert(text.clone()),
            _ => return None,
        };
        Some((self.on_edit)(edit))
    }
}

/// A one-line search field showing `text`, which turns each edit into an action with a plain function.
pub fn search_field<A: Clone + 'static>(
    text: impl Readable<String> + Clone,
    placeholder: &'static str,
    style: ParagraphStyle,
    colours: FieldColours,
    on_edit: fn(Edit) -> A,
) -> Piece<A> {
    let laid_out = {
        let text = text.clone();
        Derived::new_in_kit("search text layout", move || {
            text.with(|text| lay_out_line(if text.is_empty() { placeholder } else { text }, style))
        })
    };
    Piece::leaf("search field", Rc::new(SearchFieldLeaf { text, laid_out, style, colours, on_edit }))
        .style(Style { height: Length::Px(28.0), shrink: 0.0, ..Style::DEFAULT })
}

/// What a scrolled list shows: rows by key.
pub trait Rows: PartialEq + 'static {
    type Key: Copy + Eq + Hash + Debug + 'static;
    type Row: Clone + PartialEq + 'static;

    fn len(&self) -> usize;
    fn row(&self, index: usize) -> Option<(Self::Key, Self::Row)>;
}

/// The handle a list gives each row for the row's data, which the list writes when the row's data changes.
pub trait RowValue<T>: Sized + 'static {
    fn make(value: T) -> Self;
    fn write(&self, value: T);
}

impl<T: PartialEq + graph::Data + 'static> RowValue<T> for Reactive<T> {
    fn make(value: T) -> Self {
        Self::new("row data", value)
    }
    fn write(&self, value: T) {
        self.set(value);
    }
}

impl<T: PartialEq + 'static> RowValue<T> for graph::rc::Reactive<T> {
    fn make(value: T) -> Self {
        Self::new(value)
    }
    fn write(&self, value: T) {
        self.set(value);
    }
}

/// What a component's set-up is given besides its own data. With the `strict` feature it must be `Copy`, so no
/// shared cell can be handed to a row through it.
#[cfg(feature = "strict")]
pub trait Props: Copy + 'static {}
#[cfg(feature = "strict")]
impl<T: Copy + 'static> Props for T {}
#[cfg(not(feature = "strict"))]
pub trait Props: Clone + 'static {}
#[cfg(not(feature = "strict"))]
impl<T: Clone + 'static> Props for T {}

type RowMaker<A, R, H, P> = fn(<R as Rows>::Key, H, P) -> Piece<A>;

struct ListLeaf<A: 'static, R: Rows, S, H, P> {
    rows: S,
    row_height: f32,
    props: P,
    make_row: RowMaker<A, R, H, P>,
    owner: Scope,
    offset: Reactive<f32>,
    height: Cell<f32>,
    row_nodes: RefCell<HashMap<R::Key, (Rc<Node<A>>, H)>>,
}

impl<A: Clone + 'static, R: Rows, S: Readable<R>, H: RowValue<R::Row> + MakeAgain, P: Props> Leaf<A> for ListLeaf<A, R, S, H, P> {
    #[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "row counts and offsets are small")]
    fn placed_children(&self, size: Size) -> Vec<(Rc<Node<A>>, Rect)> {
        self.height.set(size.height);
        let row_height = self.row_height;
        self.rows.with(|rows| {
            let most = (rows.len() as f32 * row_height - size.height).max(0.0);
            let offset = self.offset.get_untracked().clamp(0.0, most);
            let first = (offset / row_height).floor() as usize;
            let last = (((offset + size.height) / row_height).ceil() as usize).min(rows.len());
            let mut kept = HashMap::new();
            let mut placed = Vec::new();
            let mut row_nodes = self.row_nodes.borrow_mut();
            for index in first..last {
                let Some((key, data)) = rows.row(index) else { continue };
                let (node, value) = match row_nodes.remove(&key) {
                    Some((node, value)) => {
                        value.write(data);
                        (node, value)
                    }
                    None => self.owner.run(|| {
                        let ((piece, value), guard) = graph::scope(format!("list row {key:?}"), || {
                            graph::setting_up(|| {
                                let value = H::make(data);
                                let kept = H::make_again(&value);
                                ((self.make_row)(key, value, self.props.clone()), kept)
                            })
                        });
                        let mut piece = piece;
                        piece.guard = Some(guard);
                        (graph::setting_up(|| piece.mount()), value)
                    }),
                };
                let top = index as f32 * row_height - offset;
                placed.push((Rc::clone(&node), Rect::new(Point::new(0.0, top), Size::new(size.width, row_height))));
                kept.insert(key, (node, value));
            }
            *row_nodes = kept;
            placed
        })
    }

    #[expect(clippy::cast_precision_loss, reason = "row counts are small")]
    fn scroll(&self, event: &ScrollEvent) -> bool {
        let by = match event.delta {
            ScrollDelta::Lines(lines) => lines.y * 40.0,
            ScrollDelta::Pixels(pixels) => pixels.y,
        };
        let most = (self.rows.with(R::len) as f32 * self.row_height - self.height.get()).max(0.0);
        self.offset.set((self.offset.get_untracked() + by).clamp(0.0, most));
        true
    }
}

/// A row value the list keeps besides the one it gave the row: a copy for arena handles, a clone for shared ones.
pub trait MakeAgain {
    fn make_again(value: &Self) -> Self;
}

impl<T> MakeAgain for Reactive<T> {
    fn make_again(value: &Self) -> Self {
        *value
    }
}

impl<T> MakeAgain for graph::rc::Reactive<T> {
    fn make_again(value: &Self) -> Self {
        value.clone()
    }
}

/// A scrolled list of rows by key. It shows only the rows in view, keeps a row while it stays in view, and sets up
/// each new row with the plain function `make_row`, given `props`, in a scope of the row's own that is dropped when
/// the row leaves the view.
pub fn list<A: Clone + 'static, R: Rows, H: RowValue<R::Row> + MakeAgain, P: Props>(
    row_height: f32,
    rows: impl Readable<R>,
    props: P,
    make_row: fn(R::Key, H, P) -> Piece<A>,
) -> Piece<A> {
    let leaf = ListLeaf::<A, R, _, H, P> {
        rows,
        row_height,
        props,
        make_row,
        owner: Scope::current(),
        offset: Reactive::new_in_kit("list offset", 0.0),
        height: Cell::new(0.0),
        row_nodes: RefCell::new(HashMap::new()),
    };
    Piece::leaf("list", Rc::new(leaf))
        .style(Style { grow: 1.0, may_shrink_to_nothing: true, ..Style::DEFAULT })
        .clipped()
}
