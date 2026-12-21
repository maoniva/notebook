use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime};
use reactive_values::{GatheredReads, Readable, set_up_in_scope_for_kit};
use taffy::prelude::length;

use crate::describing::{ControlDescriptions, ControlId};
use crate::view_tree::layer::{FrameDrawing, LayerContent, LayerKind, child_path};
use crate::view_tree::leaf::Leaf;
use crate::view_tree::node::{
    KeyboardAndWindowFocus, Layouts, Mounting, Node, ParentPlace, compute_layout,
};
use crate::view_tree::view::ShownWhen;

const OVERLAY_STEP: usize = usize::MAX;

const OVERLAY_INPUT_PART: u64 = u64::MAX;

/// What a view that opens an overlay keeps: how to set it up, and the overlay while it is mounted, going once the
/// value that shows it turned false.
pub struct NodeOverlay<A> {
    opening: ShownWhen<A>,
    mounted: Option<Box<Node<A>>>,
    going: bool,
    described_parent: Cell<Option<ControlId>>,
}

impl<A> NodeOverlay<A> {
    pub const fn new(opening: ShownWhen<A>) -> Self {
        Self {
            opening,
            mounted: None,
            going: false,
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
        reads.gather(self.opening.shown);
    }

    pub fn shown_read_stamp(&self) -> u64 {
        self.opening.shown.newest_read_stamp()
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
        let shown = overlay.opening.shown.get();
        if shown && (overlay.mounted.is_none() || overlay.going) {
            overlay.unmount(layouts, &mut self.removed_scroller_requests);
            let view = set_up_in_scope_for_kit(scope, || (overlay.opening.set_up)())
                .layer(LayerKind::Overlay);
            let mounted = Self::mount(view, mounting.frame, path);
            if let Some(state) = &mounting.host_state {
                mounted.follow_host(state);
            }
            overlay.mounted = Some(Box::new(mounted));
            overlay.going = false;
        } else if !shown
            && !overlay.going
            && let Some(mounted) = &overlay.mounted
        {
            mounted.close_leaves(mounting.time);
            overlay.going = true;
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

    fn close_leaves(&self, time: HostTime) {
        if let Some(leaf) = &self.leaf {
            leaf.close(time);
        }
        for child in &self.children {
            child.close_leaves(time);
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

    /// Every overlay mounted in the tree, in tree order, the topmost last. An overlay opened inside another is not
    /// among them (`docs/not-yet.md`).
    pub fn overlays_mut(&mut self) -> Vec<&mut Self> {
        let mut overlays = Vec::new();
        self.gather_overlays_mut(&mut overlays);
        overlays
    }

    fn gather_overlays_mut<'tree>(&'tree mut self, overlays: &mut Vec<&'tree mut Self>) {
        if self.holds.only_plain_views {
            return;
        }
        for child in &mut self.children {
            child.gather_overlays_mut(overlays);
        }
        for overlay in &mut self.overlays {
            if let Some(mounted) = overlay.mounted.as_deref_mut() {
                overlays.push(mounted);
            }
        }
    }

    /// The topmost overlay that is open, rather than going.
    pub fn topmost_open_overlay(&self) -> Option<&Self> {
        let mut topmost = None;
        self.find_open_overlay(&mut topmost);
        topmost
    }

    fn find_open_overlay<'tree>(&'tree self, topmost: &mut Option<&'tree Self>) {
        if self.holds.only_plain_views {
            return;
        }
        for child in &self.children {
            child.find_open_overlay(topmost);
        }
        if let Some(open) = self.overlays.iter().filter_map(NodeOverlay::open).last() {
            *topmost = Some(open);
        }
    }

    /// The topmost open overlay when it is made of views rather than of one leaf: its views take pointers and scrolls
    /// where they lie, as the views of the tree do.
    pub fn open_overlay_of_views(&self) -> Option<&Self> {
        self.topmost_open_overlay()
            .filter(|overlay| !overlay.is_one_leaf())
    }

    /// The layout node of this overlay while it is mounted, which a mount of it after another never shares.
    pub const fn mounted_layout(&self) -> Option<taffy::NodeId> {
        self.layout_id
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
    /// in, after the tree's own, since they lie over everything.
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
        }
    }

    /// The first leaf of the topmost open overlay, which takes its events, and its place in the app area.
    pub fn open_overlay_leaf(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.topmost_open_overlay()?.first_leaf()
    }

    fn first_leaf(&self) -> Option<(Rc<dyn Leaf<A>>, Point)> {
        self.leaf
            .as_ref()
            .map(|leaf| (Rc::clone(leaf), self.drawn_place))
            .or_else(|| self.children.iter().find_map(Self::first_leaf))
    }

    /// The leaf of the topmost open overlay that holds a text input document, with the control id the kit follows the
    /// host's text input by.
    pub fn overlay_text_input_leaf(&self) -> Option<(ControlId, Rc<dyn Leaf<A>>, Point)> {
        let overlay = self.topmost_open_overlay()?;
        let (leaf, place) = overlay.first_leaf()?;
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
        self.read_layout(layouts, &place);
    }

    /// This overlay's group, a layer of its own drawn over everything.
    pub fn overlay_group(&mut self, frame: &FrameDrawing) -> drawing::Group {
        let origin = Point::new(0.0, 0.0);
        self.group(frame, origin, &mut LayerContent::new(origin))
    }
}
