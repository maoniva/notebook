use std::cell::Cell;
use std::rc::Rc;

use drawing::{DisplayItem, Group};
use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime};
use reactive_values::{GatheredReads, Readable, set_up_in_scope_for_kit};
use taffy::prelude::length;

use crate::describing::{ControlDescriptions, ControlId};
use crate::view_tree::layer::{
    FrameDrawing, LayerContent, LayerKind, child_path, root_layer_with_overlay,
};
use crate::view_tree::leaf::{Leaf, is_same_leaf};
use crate::view_tree::node::{
    KeyboardAndWindowFocus, Layouts, Mounting, Node, ParentPlace, compute_layout,
};
use crate::view_tree::sent::Sent;
use crate::view_tree::view::OverlayOpening;

const OVERLAY_STEP: usize = usize::MAX;

const OVERLAY_INPUT_PART: u64 = u64::MAX;

/// What a view that opens an overlay keeps: how to set it up, and the overlay while it is mounted, going once the
/// value that shows it turned false, or once the overlay its opener lies in is going.
pub struct NodeOverlay<A> {
    opening: OverlayOpening<A>,
    mounted: Option<Box<Node<A>>>,
    going: bool,
    opener_is_going: bool,
    described_parent: Cell<Option<ControlId>>,
}

/// The open overlay of views that holds the focused control, by its path, and the control of its opener, then of the
/// opener of each overlay around that one, the outermost last: the opener's own, or its leaf's when that takes the
/// focus, or the nearest described view's around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayWithFocus {
    pub path: u64,
    pub openers: Vec<ControlId>,
}

impl<A> NodeOverlay<A> {
    pub const fn new(opening: OverlayOpening<A>) -> Self {
        Self {
            opening,
            mounted: None,
            going: false,
            opener_is_going: false,
            described_parent: Cell::new(None),
        }
    }

    /// Notes the control the overlay is described inside: the opener's, or the nearest described view's around it.
    pub fn set_described_parent(&self, parent: Option<ControlId>) {
        self.described_parent.set(parent);
    }

    pub fn mounted_mut(&mut self) -> Option<&mut Node<A>> {
        self.mounted.as_deref_mut()
    }

    pub fn gather_reads(&self, reads: &mut GatheredReads) {
        reads.gather(self.opening.shown_when.shown);
    }

    pub fn shown_read_stamp(&self) -> u64 {
        self.opening.shown_when.shown.newest_read_stamp()
    }

    pub fn open(&self) -> Option<&Node<A>> {
        self.mounted.as_deref().filter(|_| !self.going)
    }

    pub fn mounted(&self) -> Option<&Node<A>> {
        self.mounted.as_deref()
    }
}

impl<A: Clone + 'static> NodeOverlay<A> {
    fn unmount(&mut self, layouts: &mut Layouts, requests: &mut Vec<HostRequest>) {
        if let Some(gone) = self.mounted.take() {
            gone.forget_layout(layouts, requests);
        }
        self.going = false;
    }

    fn close(&mut self, time: HostTime) {
        if let Some(mounted) = self.mounted.as_mut().filter(|_| !self.going) {
            mounted.close_leaves_and_overlays(time);
            self.going = true;
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    pub(super) fn update_overlays(&mut self, layouts: &mut Layouts, mounting: &Mounting) {
        for place in 0..self.overlays.len() {
            self.update_overlay(place, layouts, mounting);
        }
    }

    fn update_overlay(&mut self, place: usize, layouts: &mut Layouts, mounting: &Mounting) {
        let (scope, path) = (self.scope, child_path(self.path, OVERLAY_STEP - place));
        let overlay = &mut self.overlays[place];
        let shown = overlay.opening.shown_when.shown.get() && !overlay.opener_is_going;
        if shown && (overlay.mounted.is_none() || overlay.going) {
            overlay.unmount(layouts, &mut self.removed_scroller_requests);
            let view = set_up_in_scope_for_kit(scope, || (overlay.opening.shown_when.set_up)())
                .layer(LayerKind::Overlay);
            let mounted = Self::mount(view, mounting.frame, path);
            if let Some(state) = &mounting.host_state {
                mounted.follow_host(state);
            }
            overlay.mounted = Some(Box::new(mounted));
            overlay.going = false;
        } else if !shown {
            overlay.close(mounting.time);
        }
        if overlay.going
            && overlay
                .mounted
                .as_ref()
                .is_some_and(|mounted| mounted.is_still())
        {
            overlay.unmount(layouts, &mut self.removed_scroller_requests);
        }
        if let Some(mounted) = &mut overlay.mounted {
            mounted.update_layout_tree(layouts, mounting);
        }
    }

    fn close_leaves_and_overlays(&mut self, time: HostTime) {
        if let Some(leaf) = &self.leaf {
            leaf.close(time);
        }
        for child in &mut self.children {
            child.close_leaves_and_overlays(time);
        }
        for overlay in &mut self.overlays {
            overlay.close(time);
            overlay.opener_is_going = true;
        }
    }

    /// Drops every overlay that is going at once, as a warm-up's view that showed one is put back.
    pub fn forget_going_overlays(&mut self, layouts: &mut Layouts) {
        for child in &mut self.children {
            child.forget_going_overlays(layouts);
        }
        for overlay in self.overlays.iter_mut().filter(|overlay| overlay.going) {
            overlay.unmount(layouts, &mut self.removed_scroller_requests);
        }
    }

    pub(super) fn forget_overlays(
        &mut self,
        layouts: &mut Layouts,
        requests: &mut Vec<HostRequest>,
    ) {
        for overlay in &mut self.overlays {
            overlay.unmount(layouts, requests);
        }
    }

    /// Visits every overlay mounted in the tree, in tree order, each before the ones its own views open, the topmost
    /// last.
    pub fn visit_mounted_overlays_mut(&mut self, visit: &mut impl FnMut(&mut Self)) {
        if self.holds.only_plain_views {
            return;
        }
        for child in &mut self.children {
            child.visit_mounted_overlays_mut(visit);
        }
        for mounted in self
            .overlays
            .iter_mut()
            .filter_map(NodeOverlay::mounted_mut)
        {
            visit(mounted);
            mounted.visit_mounted_overlays_mut(visit);
        }
    }

    /// The topmost overlay that is open, rather than going.
    pub fn topmost_open_overlay(&self) -> Option<&Self> {
        self.topmost_open()?.open()
    }

    fn topmost_open(&self) -> Option<&NodeOverlay<A>> {
        let mut topmost = None;
        self.visit_overlays(&mut |overlay| {
            if overlay.open().is_some() {
                topmost = Some(overlay);
            }
        });
        topmost
    }

    fn visit_overlays<'tree>(&'tree self, visit: &mut impl FnMut(&'tree NodeOverlay<A>)) {
        if self.holds.only_plain_views {
            return;
        }
        for child in &self.children {
            child.visit_overlays(visit);
        }
        for overlay in &self.overlays {
            visit(overlay);
            if let Some(mounted) = overlay.mounted() {
                mounted.visit_overlays(visit);
            }
        }
    }

    /// Whether an overlay that holds `leaf` closes at the next layout, since the value that shows it turned false.
    pub fn closes_an_overlay_holding(&self, leaf: &Rc<dyn Leaf<A>>) -> bool {
        let mut closes = false;
        self.visit_overlays(&mut |overlay| {
            closes = closes
                || (!overlay.opening.shown_when.shown.get()
                    && overlay.open().is_some_and(|open| open.holds_leaf(leaf)));
        });
        closes
    }

    fn holds_leaf(&self, leaf: &Rc<dyn Leaf<A>>) -> bool {
        self.leaf
            .as_ref()
            .is_some_and(|own| is_same_leaf(own, leaf))
            || self.children.iter().any(|child| child.holds_leaf(leaf))
            || self
                .overlays
                .iter()
                .filter_map(NodeOverlay::open)
                .any(|open| open.holds_leaf(leaf))
    }

    /// The action that closes the topmost open overlay, when it is made of views and names one.
    pub fn closing_action_of_open_overlay_of_views(&self) -> Option<Sent<A>> {
        let topmost = self.topmost_open()?;
        let is_of_views = !topmost.open()?.is_one_leaf();
        topmost.opening.close.clone().filter(|_| is_of_views)
    }

    /// The open overlay of views, topmost or not, that has the control `focused`; `around` is the nearest control
    /// described around this view.
    pub fn overlay_of_views_with_focus(
        &self,
        focused: ControlId,
        around: Option<ControlId>,
    ) -> Option<OverlayWithFocus> {
        if self.holds.only_plain_views {
            return None;
        }
        let around_inside = self.control_around_views_inside(around);
        let opener = self
            .control_id()
            .or_else(|| self.control_of_leaf_that_takes_focus())
            .or(around_inside);
        self.overlays
            .iter()
            .filter_map(NodeOverlay::open)
            .find_map(|open| {
                if !open.is_one_leaf() && open.holds_control_inside(focused) {
                    return Some(OverlayWithFocus {
                        path: open.path,
                        openers: opener.into_iter().collect(),
                    });
                }
                let mut inside = open.overlay_of_views_with_focus(focused, around_inside)?;
                inside.openers.extend(opener);
                Some(inside)
            })
            .or_else(|| {
                self.children
                    .iter()
                    .find_map(|child| child.overlay_of_views_with_focus(focused, around_inside))
            })
    }

    pub(super) fn holds_control_inside(&self, control: ControlId) -> bool {
        self.holds_control(control)
            || self
                .children
                .iter()
                .any(|child| child.holds_control_inside(control))
    }

    /// The path of this view in the tree, which stays its own while it is mounted.
    pub const fn path(&self) -> u64 {
        self.path
    }

    /// The overlay at `path` while it is open, rather than going or gone.
    pub fn open_overlay_at(&self, path: u64) -> Option<&Self> {
        let mut at_path = None;
        self.visit_open_overlays(&mut |open| {
            if open.path == path {
                at_path = Some(open);
            }
        });
        at_path
    }

    /// The paths of the open overlays of views that lie under the overlay at `path`, the lowest first.
    pub fn paths_of_overlays_of_views_under(&self, path: u64) -> Vec<u64> {
        self.open_overlays_of_views()
            .into_iter()
            .map(|open| open.path)
            .take_while(|under| *under != path)
            .collect()
    }

    /// Visits every open overlay, in tree order, the topmost last.
    pub fn visit_open_overlays<'tree>(&'tree self, visit: &mut impl FnMut(&'tree Self)) {
        self.visit_overlays(&mut |overlay| {
            if let Some(open) = overlay.open() {
                visit(open);
            }
        });
    }

    /// Visits every mounted overlay, open or going, in tree order, the topmost last.
    pub fn visit_mounted_overlays(&self, visit: &mut impl FnMut(&Self)) {
        self.visit_overlays(&mut |overlay| {
            if let Some(mounted) = overlay.mounted() {
                visit(mounted);
            }
        });
    }

    /// Visits every mounted overlay of views, open or going, in tree order.
    pub fn visit_overlays_of_views(&self, visit: &mut impl FnMut(&Self)) {
        self.visit_mounted_overlays(&mut |mounted| {
            if !mounted.is_one_leaf() {
                visit(mounted);
            }
        });
    }

    /// The open overlays made of views rather than of one leaf, the topmost last: their views take pointers and scrolls
    /// where they lie, as the views of the tree do.
    pub fn open_overlays_of_views(&self) -> Vec<&Self> {
        let mut of_views = Vec::new();
        self.visit_open_overlays(&mut |open| {
            if !open.is_one_leaf() {
                of_views.push(open);
            }
        });
        of_views
    }

    /// Whether this overlay is one leaf, as a menu, a dialog or a calendar is, rather than made of views.
    pub const fn is_one_leaf(&self) -> bool {
        self.leaf.is_some()
    }

    /// Whether a view of this overlay lies at `point`, leaving out the overlay's own view, which spans the app area.
    pub fn has_view_at(&self, point: Point) -> bool {
        self.children
            .iter()
            .any(|child| !child.is_hidden() && child.rect.contains(point))
    }

    /// Adds the descriptions of every open overlay, in tree order, each inside the control its opener is described
    /// in, after the tree's own, since they lie over everything, and before those of the overlays its own views open.
    pub fn describe_overlays(
        &self,
        focused: KeyboardAndWindowFocus,
        descriptions: &mut ControlDescriptions,
    ) {
        for child in &self.children {
            child.describe_overlays(focused, descriptions);
        }
        for (overlay, open) in
            (self.overlays.iter()).filter_map(|overlay| overlay.open().map(|open| (overlay, open)))
        {
            open.describe(overlay.described_parent.get(), focused, descriptions);
            open.describe_overlays(focused, descriptions);
        }
    }

    /// The leaf of the topmost open overlay when it is one leaf, which takes its events before the views, and its place
    /// in the app area.
    pub fn open_overlay_leaf(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.topmost_open_overlay()?.own_leaf()
    }

    fn own_leaf(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        let leaf = self.leaf.as_ref()?;
        Some((Rc::clone(leaf), self.drawn_place))
    }

    /// The leaf of the topmost open overlay when it is one leaf that holds a text input document, with the control id
    /// the kit follows the host's text input by.
    pub fn overlay_text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        let overlay = self.topmost_open_overlay()?;
        let (leaf, place) = overlay.own_leaf()?;
        leaf.text_input_content_type()?;
        Some((
            ControlId::new(overlay.name, OVERLAY_INPUT_PART),
            leaf,
            place,
        ))
    }

    /// Lays out this overlay over the whole app area, `area`, as a tree of its own.
    pub fn lay_out_overlay(&mut self, layouts: &mut Layouts, area: Size, mut place: ParentPlace) {
        let id = self
            .layout_id
            .expect("an overlay is synced before it is laid out");
        let mut style = self.style.taffy_style();
        style.size = taffy::Size {
            width: length(area.width),
            height: length(area.height),
        };
        style.position = taffy::Position::Relative;
        style.inset = taffy::Rect::auto();
        layouts
            .set_style(id, style)
            .expect("an overlay's layout node is in the layout tree");
        compute_layout(layouts, id, area);
        let origin = Point::new(0.0, 0.0);
        place.origin = origin;
        place.in_layer = origin;
        place.layer_drawn = origin;
        place.shown = Rect::new(origin, area);
        place.drawn = place.shown;
        place.in_sight = place.shown;
        self.read_layout(layouts, &place);
    }

    /// Adds this overlay's group over everything in the root's: a layer of its own, or part of the root's layer when it
    /// holds a platform view slot or its kind is off, whose content so far is `root_layer_s_content`.
    pub fn push_overlay_group(
        &mut self,
        frame: &FrameDrawing,
        root_group: &mut Group,
        root_layer_s_content: &mut LayerContent,
    ) {
        let origin = Point::new(0.0, 0.0);
        let mut content = LayerContent::new(origin);
        let group = self.group(frame, origin, &mut content);
        if group.layer.is_none()
            && let Some(root) = root_group.layer
        {
            root_layer_s_content.take_in_layer(&content, origin);
            (self.layering).note_drawn_in_root_s_layer(root_layer_s_content);
            root_group.layer = Some(root_layer_with_overlay(
                root,
                self.path,
                root_layer_s_content,
            ));
        }
        root_group.items.push(DisplayItem::Group(group));
    }
}
