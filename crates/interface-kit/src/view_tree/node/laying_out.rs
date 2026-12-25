use std::rc::Rc;

use geometry::{Point, Rect, Size};
use host_contract::{AppArea, HostRequest, HostState};
use reactive_values::{Readable, set_up_in_scope_for_kit};
use taffy::NodeId;

use crate::animation::Glide;
use crate::describing::{clipped_to, has_area};
use crate::kit_scroller::axis::AlongAxis;
use crate::view_tree::layer::{MovingGroupNumbers, drawn_area_inside_pane};

use crate::view_tree::layer::LayersOff;
use crate::view_tree::layer::child_path;
use crate::view_tree::node::scrolling::ScrolledExtent;
use crate::view_tree::node::{Layouts, Mounting, Node};

/// Where a view's parent lies, which its own place is read from: its corner in the app area, the place its children
/// are laid out from in their layer, where that layer is drawn in the app area, the part of the app area that shows,
/// the area whose views draw and whose rows a list mounts, which is the part that shows widened to the whole of each
/// pane around that shows in it and, in the content of each scroll view around, to its drawn extent and as far past it
/// as a row's shadow reaches, the same area not widened for scroll views, whose rows alone a list describes and takes
/// input for, the part of the app area that stays in sight wherever the scroll views around are
/// scrolled to, as if each had no end along its axis, and wherever a motion or a drag has the views around, as if each
/// lay where it comes to rest, the device pixels' scale, the host's state, once the host has started the app, whether a
/// view around it is out of the person's reach, and the kinds of layer that are off.
#[derive(Clone, Debug, PartialEq)]
pub struct ParentPlace {
    pub origin: Point,
    pub in_layer: Point,
    pub layer_drawn: Point,
    pub shown: Rect,
    pub drawn: Rect,
    pub drawn_without_extents: Rect,
    pub in_sight: Rect,
    pub scale: f32,
    pub host_state: HostStateSeen,
    pub out_of_reach: bool,
    pub layers_off: LayersOff,
}

/// The host's state, once the host has started the app, and how many times it has changed, which tells two apart.
#[derive(Clone, Debug, Default)]
pub struct HostStateSeen {
    state: Option<Rc<HostState>>,
    changes: u64,
}

impl PartialEq for HostStateSeen {
    fn eq(&self, other: &Self) -> bool {
        self.changes == other.changes
    }
}

impl HostStateSeen {
    pub fn state(&self) -> Option<&HostState> {
        self.state.as_deref()
    }

    pub fn area(&self) -> Option<AppArea> {
        self.state().map(|state| state.area)
    }

    /// The state, shared, for a caller to hold.
    pub fn kept_state(&self) -> Option<Rc<HostState>> {
        self.state.clone()
    }

    pub fn follow(&mut self, state: HostState) {
        self.state = Some(Rc::new(state));
        self.changes += 1;
    }
}

impl ParentPlace {
    /// The place `by` further along, for a view placed by its parent rather than by the layout, as a list's row.
    pub fn moved_by(&self, by: Point) -> Self {
        Self {
            origin: sum(self.origin, by),
            in_layer: sum(self.in_layer, by),
            ..self.clone()
        }
    }
}

fn sum(point: Point, by: Point) -> Point {
    Point::new(point.x + by.x, point.y + by.y)
}

impl<A: Clone + 'static> Node<A> {
    fn update_shown(&mut self, layouts: &mut Layouts, mounting: &Mounting) {
        let Some(shown_when) = &self.shown_when else {
            return;
        };
        let shown = shown_when.shown.get();
        if shown && self.children.is_empty() {
            let view = set_up_in_scope_for_kit(self.scope, || (shown_when.set_up)());
            let mut child = Self::mount(view, mounting.frame, child_path(self.path, 0));
            child.set_part(self.part);
            if let Some(state) = &mounting.host_state {
                child.follow_host(state);
            }
            self.children.push(child);
        } else if !shown && let Some(child) = self.children.pop() {
            child.forget_layout(layouts, &mut self.removed_scroller_requests);
        }
    }

    pub(super) fn forget_layout(mut self, layouts: &mut Layouts, requests: &mut Vec<HostRequest>) {
        self.forget_overlays(layouts, requests);
        requests.append(&mut self.removed_scroller_requests);
        for child in std::mem::take(&mut self.children) {
            child.forget_layout(layouts, requests);
        }
        if let Some(scroller) = &self.scroller {
            scroller.remove(requests);
        }
        if let Some(id) = self.layout_id {
            layouts
                .remove(id)
                .expect("a mounted view's layout node is in the layout tree");
        }
    }

    /// Brings the layout tree up to date with the views: their children, and every leaf's measured size, which is a
    /// tracked read.
    pub fn update_layout_tree(&mut self, layouts: &mut Layouts, mounting: &Mounting) -> NodeId {
        if let Some(id) = self.left_out_of_layout_update() {
            return id;
        }
        self.timed_visit(|node| node.untimed_update_layout_tree(layouts, mounting))
    }

    fn untimed_update_layout_tree(&mut self, layouts: &mut Layouts, mounting: &Mounting) -> NodeId {
        self.update_shown(layouts, mounting);
        self.update_overlays(layouts, mounting);
        self.update_keyed_views(layouts, mounting);
        let id = if let Some(id) = self.layout_id {
            id
        } else {
            let id = layouts
                .new_leaf(self.style.taffy_style())
                .expect("the layout tree takes a new node");
            self.layout_id = Some(id);
            id
        };
        if let Some(styled) = self.styled {
            let style = styled.get();
            if style != self.style {
                self.style = style;
                layouts
                    .set_style(id, style.taffy_style())
                    .expect("a mounted view's layout node is in the layout tree");
            }
        }
        if let Some(measured) = self.measured {
            let size = measured.get();
            if self.last_walk.measured_size != Some(size) {
                layouts
                    .set_node_context(id, Some(size))
                    .expect("a mounted view's layout node is in the layout tree");
                layouts
                    .mark_dirty(id)
                    .expect("a mounted view's layout node is in the layout tree");
                self.last_walk.measured_size = Some(size);
            }
        }
        self.update_layout_children(id, layouts, mounting);
        id
    }

    fn update_layout_children(&mut self, id: NodeId, layouts: &mut Layouts, mounting: &Mounting) {
        let children = if self.rows.is_some() {
            &mut []
        } else {
            self.children.as_mut_slice()
        };
        let mut changed = self.layout_children.len() != children.len();
        self.layout_children.truncate(children.len());
        for (place, child) in children.iter_mut().enumerate() {
            let child_id = child.update_layout_tree(layouts, mounting);
            match self.layout_children.get_mut(place) {
                Some(kept) => changed |= std::mem::replace(kept, child_id) != child_id,
                None => self.layout_children.push(child_id),
            }
        }
        if changed {
            layouts
                .set_children(id, &self.layout_children)
                .expect("a mounted view's layout node is in the layout tree");
        }
    }

    /// Takes each view's place and size from the laid-out tree, under its parent's place, and works out where it is
    /// drawn: its place in its layer, worked out from the layer's laid-out locations alone and rounded to whole device
    /// pixels, from where its layer is drawn. A list mounts the rows that meet the area whose views draw,
    /// which a scroll view narrows and a pane that shows widens to the whole of itself.
    pub fn read_layout(&mut self, layouts: &mut Layouts, parent: &ParentPlace) {
        if self.left_out_of_placing(layouts, parent) {
            return;
        }
        self.timed_visit(|node| node.untimed_read_layout(layouts, parent));
    }

    fn untimed_read_layout(&mut self, layouts: &mut Layouts, parent: &ParentPlace) {
        let id = self
            .layout_id
            .expect("a view is synced before it is laid out");
        let layout = layouts
            .layout(id)
            .expect("a mounted view's layout node is in the layout tree");
        let size = Size::new(layout.size.width, layout.size.height);
        if let Some(glide) = self.motion.glide {
            glide.lay_out_at(Point::new(layout.location.x, layout.location.y));
        }
        let numbers = self.layering.read_group_numbers();
        let location = Point::new(
            layout.location.x + numbers.now.offset.x,
            layout.location.y + numbers.now.offset.y,
        );
        self.write_size(size);
        self.rect = Rect::new(sum(parent.origin, location), size);
        self.last_walk.shown_area = parent.shown;
        let in_layer = sum(parent.in_layer, location);
        self.drawn_place = sum(
            parent.layer_drawn,
            in_layer.rounded_to_device_pixels(parent.scale),
        );
        self.write_drawn_rect();
        let children_in_layer = self
            .layering
            .read_laid_out_in_layer(in_layer, parent.layers_off);
        let out_of_reach = self.hide_views_of_hovered_row_if_out_of_reach() || parent.out_of_reach;
        let in_sight = self.part_in_sight(parent.in_sight.moved_by(numbers.offset_from_rest));
        self.lay_out_scroller(layouts, parent, in_sight, out_of_reach);
        let drawn = self.lay_out_drawn_area(layouts, parent);
        let inside = ParentPlace {
            origin: self.rect.origin,
            in_layer: children_in_layer,
            layer_drawn: if self.layering.declares_layer() {
                self.drawn_place
            } else {
                parent.layer_drawn
            },
            shown: self.clipped_to_own_rect(parent.shown),
            drawn,
            drawn_without_extents: self.drawn_area_inside(parent.drawn_without_extents),
            in_sight: (self.scroller.as_ref())
                .map_or(in_sight, |scroller| scroller.axis().endless_along(in_sight)),
            scale: parent.scale,
            host_state: parent.host_state.clone(),
            out_of_reach,
            layers_off: parent.layers_off,
        };
        if self.rows.is_some() {
            self.place_rows(layouts, &inside);
            return;
        }
        for child in &mut self.children {
            child.read_layout(layouts, &inside);
        }
    }

    fn write_size(&self, size: Size) {
        if size != self.rect.size {
            self.size.set(size);
            if let Some(leaf) = &self.leaf {
                leaf.sized(size);
            }
        }
    }

    fn lay_out_drawn_area(&mut self, layouts: &Layouts, parent: &ParentPlace) -> Rect {
        let viewport = self.drawn_area_inside(parent.drawn);
        self.lay_out_drawn_extent(layouts, viewport, parent.layers_off)
            .map_or(viewport, |extent| extent.drawn_area)
    }

    fn lay_out_drawn_extent(
        &mut self,
        layouts: &Layouts,
        viewport: Rect,
        layers_off: LayersOff,
    ) -> Option<ScrolledExtent> {
        let scroller = self.scroller.as_ref()?;
        let content = self.children.first_mut()?;
        let extent = if content.layering.may_declare_layer(layers_off) && has_area(viewport) {
            let laid_out = layouts
                .layout(content.layout_id?)
                .expect("a mounted view's layout node is in the layout tree");
            let content_start = Point::new(laid_out.location.x, laid_out.location.y);
            Some(scroller.draw_extent_around(viewport, sum(self.rect.origin, content_start)))
        } else {
            scroller.draw_only_what_shows();
            None
        };
        (content.layering).cover_while_it_draws(extent.map(|extent| extent.covered));
        extent
    }

    fn write_drawn_rect(&self) {
        let drawn_rect = self.drawn_rect();
        if let Some(drawn_rect_kept_in) = self.drawn_rect_kept_in
            && drawn_rect_kept_in.get_untracked_for_kit() != drawn_rect
        {
            drawn_rect_kept_in.set(drawn_rect);
        }
    }

    fn drawn_area_inside(&self, drawn_area: Rect) -> Rect {
        self.clipped_to_own_rect(if self.layering.declares_pane() {
            drawn_area_inside_pane(drawn_area, self.rect)
        } else {
            drawn_area
        })
    }

    fn clipped_to_own_rect(&self, area: Rect) -> Rect {
        if self.clips_children() {
            area.part_inside(self.rect)
        } else {
            area
        }
    }

    fn part_in_sight(&self, around: Rect) -> Rect {
        if self.clips_children() {
            clipped_to(self.rect, around)
        } else {
            around
        }
    }

    fn lay_out_scroller(
        &self,
        layouts: &Layouts,
        parent: &ParentPlace,
        in_sight: Rect,
        out_of_reach: bool,
    ) {
        let Some(content) = self.children.first().and_then(|child| child.layout_id) else {
            return;
        };
        let laid_out = layouts
            .layout(content)
            .expect("a mounted view's layout node is in the layout tree");
        self.place_scroller(
            Size::new(laid_out.size.width, laid_out.size.height),
            parent.host_state.state(),
            if out_of_reach {
                Rect::default()
            } else {
                parent.shown
            },
            in_sight,
        );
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

pub(super) fn with_glide(
    group_numbers: Option<Box<dyn Fn() -> MovingGroupNumbers>>,
    glide: Option<Glide>,
) -> Option<Box<dyn Fn() -> MovingGroupNumbers>> {
    let Some(glide) = glide else {
        return group_numbers;
    };
    Some(Box::new(move || {
        (group_numbers.as_ref())
            .map_or(MovingGroupNumbers::NONE, |numbers| numbers())
            .moved_by_a_motion(glide.group_offset())
    }))
}
