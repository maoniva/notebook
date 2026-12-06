use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HitKind, HostTime, KeyEvent};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::keyboard_focus::draw_focus_ring;
use crate::theme::Theme;
use crate::view_tree::layer::{GroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::style::Style;
use crate::view_tree::view::{Look, ShownWhen, View, ViewDescription};
use crate::view_tree::wrapped::WrappedControl;

mod focus_and_keys;
mod layering;
mod rows;
mod scrolling;
mod wrapped_controls;

pub use focus_and_keys::{Described, KeyTaken};
use layering::NodeLayering;
use rows::{NodeList, NodeRows};
use scrolling::NodeScroller;

pub type Layouts = TaffyTree<Size>;

/// Where a view's parent lies, which its own place is read from: its corner in the app area, the place its children
/// are laid out from in their layer, where that layer is drawn in the app area, the part of the app area that shows,
/// and the device pixels' scale.
#[derive(Clone, Copy, Debug)]
pub struct ParentPlace {
    pub origin: Point,
    pub in_layer: Point,
    pub layer_drawn: Point,
    pub shown: Rect,
    pub scale: f32,
}

impl ParentPlace {
    /// The place `by` further along, for a view placed by its parent rather than by the layout, as a list's row.
    pub fn moved_by(self, by: Point) -> Self {
        Self {
            origin: sum(self.origin, by),
            in_layer: sum(self.in_layer, by),
            ..self
        }
    }
}

fn sum(point: Point, by: Point) -> Point {
    Point::new(point.x + by.x, point.y + by.y)
}

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    pub(crate) name: &'static str,
    pub(crate) style: Style,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    measured_size: Option<Size>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    wrapped: Option<Box<dyn WrappedControl>>,
    looks: Rc<Vec<Look>>,
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    frame_time: Reactive<HostTime>,
    path: u64,
    layering: NodeLayering,
    press: Option<A>,
    haptic_on_press: Option<Haptic>,
    on_key: Option<fn(&KeyEvent) -> Option<A>>,
    description: Option<ViewDescription>,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    scroller: Option<NodeScroller>,
    list: Option<NodeList<A>>,
    rows: Option<NodeRows<A>>,
    row_key: Option<u64>,
    part: u64,
    hover_shown: Option<Reactive<bool>>,
    root_size: Option<Size>,
    main_control: bool,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    drawn_place: Point,
    _scope_owners: Vec<ScopeOwner>,
}

fn draw_view<A: 'static>(
    looks: &[Look],
    leaf: Option<&Rc<dyn Leaf<A>>>,
    context: &DrawContext,
    focus_ring_shown: Reactive<bool>,
) -> DisplayList {
    let mut display_list = DisplayList::new();
    for look in looks {
        look(context, &mut display_list);
    }
    if let Some(leaf) = leaf {
        leaf.draw(context, &mut display_list);
    }
    if focus_ring_shown.get() {
        draw_focus_ring(
            Rect::new(Point::new(0.0, 0.0), context.size()),
            &Theme::LIGHT,
            &mut display_list,
        );
    }
    display_list
}

struct NodeValues {
    hover_shown: Option<Reactive<bool>>,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    measured: Option<Derived<Size>>,
    drawing: Option<Derived<DisplayList>>,
    group_numbers: Option<Derived<GroupNumbers>>,
}

struct ValuesOf<'view, A> {
    name: &'static str,
    leaf: Option<&'view Rc<dyn Leaf<A>>>,
    rows: Option<&'view NodeRows<A>>,
    drawn_looks: Option<Rc<Vec<Look>>>,
    shown_while_row_hovered: bool,
}

impl NodeValues {
    fn new<A: 'static>(
        view: ValuesOf<'_, A>,
        frame_time: Reactive<HostTime>,
        group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    ) -> Self {
        let ValuesOf {
            name,
            leaf,
            rows,
            drawn_looks,
            shown_while_row_hovered,
        } = view;
        let hover_shown = shown_while_row_hovered
            .then(|| Reactive::new_for_kit("view shown on its row's hover", false));
        let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
        let hovered = Reactive::new_for_kit("view hovered", false);
        let focused = Reactive::new_for_kit("view focused", false);
        let focus_ring_shown = Reactive::new_for_kit("view focus ring shown", false);
        let measured = leaf
            .cloned()
            .map(|leaf| derived_for_kit(name, move || leaf.measure()))
            .or_else(|| {
                rows.cloned()
                    .map(|rows| derived_for_kit(name, move || rows.content_size()))
            });
        let drawn_leaf = leaf.cloned();
        let drawing = drawn_looks.map(|looks| {
            derived_for_kit(name, move || {
                if hover_shown.is_some_and(|shown| !shown.get()) {
                    return DisplayList::new();
                }
                let context = DrawContext {
                    size: size.get(),
                    hovered,
                    focused,
                    frame_time,
                };
                draw_view(&looks, drawn_leaf.as_ref(), &context, focus_ring_shown)
            })
        });
        Self {
            hover_shown,
            size,
            hovered,
            focused,
            focus_ring_shown,
            measured,
            drawing,
            group_numbers: group_numbers.map(|numbers| derived_for_kit("group numbers", numbers)),
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    /// Mounts `view` at `path` and every view inside it, making each one's values in the scope it was built in.
    pub fn mount(view: View<A>, frame_time: Reactive<HostTime>, path: u64) -> Self {
        let View {
            name,
            style,
            children,
            leaf,
            wrapped,
            looks,
            press,
            haptic_on_press,
            on_key,
            description,
            hit_kind,
            shown_when,
            layer,
            group_numbers,
            scroller,
            list,
            rows,
            shown_while_row_hovered,
            main_control,
            scope,
            scope_owners,
            ..
        } = view;
        let rows = rows.map(NodeRows::new);
        let children = children
            .into_iter()
            .enumerate()
            .map(|(index, child)| Self::mount(child, frame_time, child_path(path, index)))
            .collect();
        let looks = Rc::new(looks);
        let drawn_looks = wrapped.is_none().then(|| Rc::clone(&looks));
        let values = set_up_in_scope_for_kit(scope, || {
            NodeValues::new(
                ValuesOf {
                    name,
                    leaf: leaf.as_ref(),
                    rows: rows.as_ref(),
                    drawn_looks,
                    shown_while_row_hovered,
                },
                frame_time,
                group_numbers,
            )
        });
        Self {
            name,
            style,
            children,
            measured: values.measured,
            measured_size: None,
            leaf,
            wrapped,
            looks,
            drawing: values.drawing,
            drawing_runs: 0,
            size: values.size,
            hovered: values.hovered,
            focused: values.focused,
            focus_ring_shown: values.focus_ring_shown,
            frame_time,
            path,
            layering: NodeLayering::new(layer, values.group_numbers),
            press,
            haptic_on_press,
            on_key,
            description,
            hit_kind,
            shown_when,
            scroller: scroller.map(NodeScroller::new),
            list: list.map(NodeList::new),
            rows,
            row_key: None,
            part: 0,
            hover_shown: values.hover_shown,
            root_size: None,
            main_control,
            scope,
            layout_id: None,
            layout_children: Vec::new(),
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            drawn_place: Point::new(0.0, 0.0),
            _scope_owners: scope_owners,
        }
    }

    fn update_shown(&mut self, layouts: &mut Layouts, frame_time: Reactive<HostTime>) {
        let Some(shown_when) = &self.shown_when else {
            return;
        };
        let shown = shown_when.shown.get();
        if shown && self.children.is_empty() {
            let view = set_up_in_scope_for_kit(self.scope, || (shown_when.set_up)());
            self.children
                .push(Self::mount(view, frame_time, child_path(self.path, 0)));
        } else if !shown && let Some(child) = self.children.pop() {
            child.forget_layout(layouts);
        }
    }

    fn forget_layout(&self, layouts: &mut Layouts) {
        for child in &self.children {
            child.forget_layout(layouts);
        }
        if let Some(id) = self.layout_id {
            layouts
                .remove(id)
                .expect("a mounted view's layout node is in the layout tree");
        }
    }

    /// Brings the layout tree up to date with the views: their children, and every leaf's measured size, which is a
    /// tracked read.
    pub fn update_layout_tree(
        &mut self,
        layouts: &mut Layouts,
        frame_time: Reactive<HostTime>,
    ) -> NodeId {
        self.update_shown(layouts, frame_time);
        let id = if let Some(id) = self.layout_id {
            id
        } else {
            let id = layouts
                .new_leaf(self.style.taffy_style())
                .expect("the layout tree takes a new node");
            self.layout_id = Some(id);
            id
        };
        if let Some(measured) = self.measured {
            let size = measured.get();
            if self.measured_size != Some(size) {
                layouts
                    .set_node_context(id, Some(size))
                    .expect("a mounted view's layout node is in the layout tree");
                layouts
                    .mark_dirty(id)
                    .expect("a mounted view's layout node is in the layout tree");
                self.measured_size = Some(size);
            }
        }
        let children: Vec<NodeId> = if self.rows.is_some() {
            Vec::new()
        } else {
            self.children
                .iter_mut()
                .map(|child| child.update_layout_tree(layouts, frame_time))
                .collect()
        };
        if children != self.layout_children {
            layouts
                .set_children(id, &children)
                .expect("a mounted view's layout node is in the layout tree");
            self.layout_children = children;
        }
        id
    }

    /// Takes each view's place and size from the laid-out tree, under its parent's place, and works out where it is
    /// drawn: its place in its layer, worked out from the layer's laid-out locations alone and rounded to whole device
    /// pixels, from where its layer is drawn. A list mounts the rows that show in the part of the app area that shows,
    /// which a scroll view narrows.
    pub fn read_layout(&mut self, layouts: &mut Layouts, parent: ParentPlace) {
        let id = self
            .layout_id
            .expect("a view is synced before it is laid out");
        let layout = layouts
            .layout(id)
            .expect("a mounted view's layout node is in the layout tree");
        let size = Size::new(layout.size.width, layout.size.height);
        let numbers = self.layering.read_group_numbers();
        let location = Point::new(
            layout.location.x + numbers.offset.x,
            layout.location.y + numbers.offset.y,
        );
        self.rect = Rect::new(sum(parent.origin, location), size);
        let in_layer = sum(parent.in_layer, location);
        self.drawn_place = sum(
            parent.layer_drawn,
            in_layer.rounded_to_device_pixels(parent.scale),
        );
        let children_in_layer = self.layering.read_laid_out_in_layer(in_layer);
        self.size.set(size);
        if let Some(content) = self.children.first().and_then(|child| child.layout_id) {
            let laid_out = layouts
                .layout(content)
                .expect("a mounted view's layout node is in the layout tree");
            self.place_scroller(Size::new(laid_out.size.width, laid_out.size.height));
        }
        let inside = ParentPlace {
            origin: self.rect.origin,
            in_layer: children_in_layer,
            layer_drawn: if self.layering.declares_layer() {
                self.drawn_place
            } else {
                parent.layer_drawn
            },
            shown: if self.scroller.is_some() {
                parent
                    .shown
                    .overlap(self.rect)
                    .unwrap_or_else(|| Rect::new(self.rect.origin, Size::new(0.0, 0.0)))
            } else {
                parent.shown
            },
            scale: parent.scale,
        };
        if self.rows.is_some() {
            self.place_rows(layouts, inside);
            return;
        }
        for child in &mut self.children {
            child.read_layout(layouts, inside);
        }
    }

    /// Adds the names of the views whose drawing ran since the last time it was asked, in tree order.
    pub fn gather_drawn_again(&mut self, drawn_again: &mut Vec<String>) {
        if let Some(drawing) = self.drawing {
            let runs = drawing.runs();
            if runs != self.drawing_runs {
                drawn_again.push(self.shown_name());
                self.drawing_runs = runs;
            }
        }
        for child in &mut self.children {
            child.gather_drawn_again(drawn_again);
        }
    }

    /// Marks hovered the views under `point`, at each level the topmost child that takes the pointer there, or the
    /// topmost child under it where none does, and every other view not hovered. A wrapped control follows the
    /// pointer itself.
    /// A view shown while its row is hovered shows while the pointer is over the row it is in, `row_hovered`.
    pub fn set_hovered(&self, point: Option<Point>, row_hovered: bool) {
        let under = point.filter(|point| self.rect.contains(*point));
        self.hovered.set(under.is_some() && self.wrapped.is_none());
        let row_hovered = if self.row_key.is_some() {
            under.is_some()
        } else {
            row_hovered
        };
        if let Some(shown) = self.hover_shown {
            shown.set(row_hovered);
        }
        let topmost = under.and_then(|point| {
            self.children
                .iter()
                .rposition(|child| child.takes_pointer_at(point))
                .or_else(|| {
                    self.children
                        .iter()
                        .rposition(|child| child.rect.contains(point))
                })
        });
        for (index, child) in self.children.iter().enumerate() {
            child.set_hovered(under.filter(|_| topmost == Some(index)), row_hovered);
        }
    }

    fn takes_pointer_at(&self, point: Point) -> bool {
        !self.is_hidden()
            && self.rect.contains(point)
            && (self.press.is_some()
                || self.hit_kind.is_some()
                || self.wrapped.is_some()
                || self.leaf.as_ref().is_some_and(|leaf| leaf.takes_focus())
                || self
                    .children
                    .iter()
                    .any(|child| child.takes_pointer_at(point)))
    }

    /// The action of the topmost view under `point` that takes a press, and the haptic it plays with it: the children
    /// from the last, then this view.
    pub fn press_at(&self, point: Point) -> Option<(&A, Option<Haptic>)> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_at(point))
            .or_else(|| {
                self.press
                    .as_ref()
                    .map(|press| (press, self.haptic_on_press))
            })
    }

    /// What the topmost view under `point` that gives a hit kind says lies there. A wrapped control that answers the
    /// background gives none.
    pub fn hit_kind_at(&self, point: Point) -> Option<HitKind> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        let wrapped_kind = self
            .wrapped
            .as_ref()
            .map(|wrapped| wrapped.hit_kind(self.in_own_coordinates(point)))
            .filter(|kind| *kind != HitKind::Background);
        if wrapped_kind.is_some() {
            return wrapped_kind;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_kind_at(point))
            .or(self.hit_kind)
    }

    /// The name a script and a failing check give the view.
    pub fn shown_name(&self) -> String {
        self.row_key.map_or_else(
            || self.name.to_owned(),
            |key| format!("{} row {key}", self.name),
        )
    }

    /// Whether the view is one shown while its row is hovered, and the pointer is not over the row.
    fn is_hidden(&self) -> bool {
        self.hover_shown
            .is_some_and(|shown| !shown.get_untracked_for_kit())
    }

    fn in_own_coordinates(&self, point: Point) -> Point {
        Point::new(point.x - self.drawn_place.x, point.y - self.drawn_place.y)
    }

    /// Whether every leaf is at rest.
    pub fn is_still(&self) -> bool {
        self.leaf.as_ref().is_none_or(|leaf| leaf.is_still())
            && self.list.as_ref().is_none_or(NodeList::is_still)
            && self.children.iter().all(Self::is_still)
    }
}

/// Lays out the tree under `root` at `size`, each leaf at its measured size.
pub fn compute_layout(layouts: &mut Layouts, root: NodeId, size: Size) {
    let available = taffy::Size {
        width: taffy::AvailableSpace::Definite(size.width),
        height: taffy::AvailableSpace::Definite(size.height),
    };
    layouts
        .compute_layout_with_measure(root, available, |inputs, _, measured, style| {
            let measured = measured.map_or(taffy::Size::ZERO, |size| taffy::Size {
                width: size.width,
                height: size.height,
            });
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, _| taffy::Size {
                    width: known.width.unwrap_or(measured.width),
                    height: known.height.unwrap_or(measured.height),
                },
            )
        })
        .expect("the layout tree lays out");
}
