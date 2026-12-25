use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::{AppArea, HostTime, ScrollerName};
use reactive_values::{Reactive, ScopeOwner, scope};
use taffy::TaffyTree;

use crate::animation::with_frame_time;
use crate::view_tree::layer::{FrameDrawing, LayersOff, ROOT_PATH};
use crate::view_tree::leaf::FrameValues;
use crate::view_tree::node::{HostStateSeen, Layouts, Mounting, Node, ParentPlace, compute_layout};
use crate::view_tree::style::{Length, Style};
use crate::view_tree::view::{View, column};

/// Views mounted apart from the app's, which take no events: they draw as the app's would, held or scrolled as they
/// are asked to be, for a host to warm its renderer up with.
///
/// They send no action, ask the host for nothing and declare no layers, and dropping them drops every value they made.
pub struct StillViews<A> {
    tree: Node<A>,
    layouts: Layouts,
    area: AppArea,
    mounting: Mounting,
    _scope: ScopeOwner,
}

impl<A> std::fmt::Debug for StillViews<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StillViews")
            .field("area", &self.area)
            .finish_non_exhaustive()
    }
}

impl<A: Clone + 'static> StillViews<A> {
    /// The view `set_up` gives, mounted in a scope of its own and laid out in an app area like `area`, at `time`.
    pub fn new(area: AppArea, time: HostTime, set_up: impl FnOnce() -> View<A>) -> Self {
        let ((tree, frame), scope) = scope("still views", || {
            let frame = FrameValues {
                time: Reactive::new_for_kit("frame time", time),
                device_scale: Reactive::new_for_kit("device pixel scale", area.scale.0),
            };
            let over_the_area = column((with_frame_time(frame.time, time, set_up),)).style(Style {
                width: Length::Fixed(area.size.width),
                height: Length::Fixed(area.size.height),
                ..Style::COLUMN
            });
            let mut tree = Node::mount(over_the_area, frame, ROOT_PATH);
            tree.declare_no_layers();
            (tree, frame)
        });
        let mut layouts = TaffyTree::new();
        layouts.disable_rounding();
        let mut views = Self {
            tree,
            layouts,
            area,
            mounting: Mounting {
                frame,
                time,
                host_state: None,
            },
            _scope: scope,
        };
        views.lay_out();
        views
    }

    /// Shows the first view named `name` with a press held on it, and says whether there is one and it
    /// takes presses.
    #[must_use]
    pub fn show_held(&self, name: &str) -> bool {
        self.tree.show_held(name)
    }

    /// Scrolls the scroll view that keeps the scroller `scroller` to `offset` from its start, no further than its ends,
    /// and says whether there is one.
    #[must_use]
    pub fn scroll_to(&self, scroller: ScrollerName, offset: f64) -> bool {
        self.tree.scroll_scroller_to(scroller, offset)
    }

    /// Draws the views over `display_list`.
    pub fn draw(&mut self, display_list: &mut DisplayList) {
        self.lay_out();
        let group = self.tree.root_group(&FrameDrawing {
            scale: self.area.scale.0,
            scale_stamp: 0,
            shown_area: Rect::new(Point::new(0.0, 0.0), self.area.size),
            drawn_area: Rect::new(Point::new(0.0, 0.0), self.area.size),
            selection_views_leaf: None,
            layer_handed_on: false,
        });
        display_list.push(DisplayItem::Group(group));
    }

    fn lay_out(&mut self) {
        let root = self
            .tree
            .update_layout_tree(&mut self.layouts, &self.mounting);
        compute_layout(&mut self.layouts, root, self.area.size);
        let origin = Point::new(0.0, 0.0);
        self.tree.read_layout(
            &mut self.layouts,
            &ParentPlace {
                origin,
                in_layer: origin,
                layer_drawn: origin,
                shown: Rect::new(origin, self.area.size),
                drawn: Rect::new(origin, self.area.size),
                in_sight: Rect::new(origin, self.area.size),
                scale: self.area.scale.0,
                host_state: HostStateSeen::default(),
                out_of_reach: false,
                layers_off: LayersOff::NONE,
            },
        );
    }
}
