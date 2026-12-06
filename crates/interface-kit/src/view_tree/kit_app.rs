use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostState, HostTime, PointerButton, PointerEvent, PointerPhase, TextInputDocument,
};
use reactive_values::{
    CheckSwitch, Reactive, ScopeOwner, check_derived_values, check_switch, revision, scope,
    take_in_answers,
};
use taffy::prelude::length;
use taffy::{AvailableSpace, TaffyTree};

use crate::describing::{ControlDescriptions, DescribesControls};
use crate::view_tree::layer::{FrameDrawing, LayerContent, LayerKind, ROOT_PATH, check_layer_keys};
use crate::view_tree::node::{Layouts, Node};
use crate::view_tree::view::View;
use crate::view_tree::wrapped::WrappedControl;

/// What an app gives the kit's app: its model and the plain functions around it.
#[derive(Debug)]
pub struct KitParts<M, V, A> {
    /// The interface model the app starts with.
    pub model: M,
    /// Makes the model's reactive values, in the root's scope, from the model.
    pub make_values: fn(&M) -> V,
    /// Writes the model into its reactive values after an action, each value stamped only if it changed.
    pub stamp_values: fn(&M, V),
    /// Sets up the root view, given the model's values.
    pub root: fn(V) -> View<A>,
    /// Applies an action to the model, giving back the new model (ADR 0014).
    pub apply: fn(M, A) -> M,
    /// The action, if any, for a host event that no view takes, such as a wake from another thread.
    pub other_events: fn(&M, &HostEvent) -> Option<A>,
}

/// An app run as a view tree: it implements the host contract for a root set-up and the app's model, lays the tree
/// out, routes events through it and draws it (`docs/design/components.md`).
pub struct KitApp<M, V, A> {
    model: Option<M>,
    values: V,
    stamp_values: fn(&M, V),
    apply: fn(M, A) -> M,
    other_events: fn(&M, &HostEvent) -> Option<A>,
    tree: Node<A>,
    layouts: Layouts,
    laid_out_area: Option<Size>,
    frame_time: Reactive<HostTime>,
    scale: Reactive<f32>,
    state: Option<HostState>,
    requests: Vec<HostRequest>,
    drawn_again: Vec<&'static str>,
    root_scope: ScopeOwner,
}

impl<M, V, A> std::fmt::Debug for KitApp<M, V, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KitApp")
            .field("state", &self.state)
            .field("drawn_again", &self.drawn_again)
            .field("root_scope", &self.root_scope)
            .finish_non_exhaustive()
    }
}

impl<M, V: Copy, A: Clone + Send + 'static> KitApp<M, V, A> {
    /// The app with `parts`, its root set up in a scope of its own with the model's values.
    #[must_use]
    pub fn new(parts: KitParts<M, V, A>) -> Self {
        let KitParts {
            model,
            make_values,
            stamp_values,
            root,
            apply,
            other_events,
        } = parts;
        let ((values, frame_time, scale, tree), root_scope) = scope("root", || {
            let values = make_values(&model);
            let frame_time = Reactive::new_for_kit("frame time", HostTime::default());
            let scale = Reactive::new_for_kit("device pixel scale", 1.0_f32);
            let tree = Node::mount(root(values).layer(LayerKind::Root), frame_time, ROOT_PATH);
            (values, frame_time, scale, tree)
        });
        let mut layouts = TaffyTree::new();
        layouts.disable_rounding();
        Self {
            model: Some(model),
            values,
            stamp_values,
            apply,
            other_events,
            tree,
            layouts,
            laid_out_area: None,
            frame_time,
            scale,
            state: None,
            requests: Vec::new(),
            drawn_again: Vec::new(),
            root_scope,
        }
    }

    const fn model(&self) -> &M {
        self.model
            .as_ref()
            .expect("the model is back once its action is applied")
    }

    /// The views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[&'static str] {
        &self.drawn_again
    }

    /// Every wrapped control in the tree, in tree order, for an app that reads a control's own state, such as a test
    /// app's field selection, while its controls are wrapped; each can be downcast through `Any`.
    #[must_use]
    pub fn wrapped_controls(&self) -> Vec<&dyn WrappedControl> {
        let mut wrapped = Vec::new();
        self.tree.gather_wrapped(&mut wrapped);
        wrapped
    }

    fn apply_action(&mut self, action: A) {
        let model = self
            .model
            .take()
            .expect("the model is back once its action is applied");
        let model = (self.apply)(model, action);
        (self.stamp_values)(&model, self.values);
        self.model = Some(model);
    }

    fn route_pointer(&self, pointer: &PointerEvent) -> Option<A> {
        let point = match pointer.phase {
            PointerPhase::Leave | PointerPhase::Cancel => None,
            PointerPhase::Enter | PointerPhase::Move | PointerPhase::Down | PointerPhase::Up => {
                Some(pointer.position)
            }
        };
        self.tree.set_hovered(point);
        let pressed =
            pointer.phase == PointerPhase::Down && pointer.button == Some(PointerButton::Primary);
        point
            .filter(|_| pressed)
            .and_then(|point| self.tree.press_at(point).cloned())
    }

    fn lay_out(&mut self, area: Size) {
        let root = self
            .tree
            .update_layout_tree(&mut self.layouts, self.frame_time);
        if self.laid_out_area != Some(area) {
            let mut style = self.tree.style.taffy_style();
            style.size = taffy::Size {
                width: length(area.width),
                height: length(area.height),
            };
            self.layouts
                .set_style(root, style)
                .expect("the root's layout node is in the layout tree");
            self.laid_out_area = Some(area);
        }
        let available = taffy::Size {
            width: AvailableSpace::Definite(area.width),
            height: AvailableSpace::Definite(area.height),
        };
        self.layouts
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
        let origin = Point::new(0.0, 0.0);
        self.tree.read_layout(&self.layouts, origin, origin);
    }

    fn want_frame(&mut self) {
        if !self.requests.contains(&HostRequest::Frame) {
            self.requests.push(HostRequest::Frame);
        }
    }
}

impl<M, V: Copy, A: Clone + Send + 'static> App for KitApp<M, V, A> {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        let revision_before = revision();
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.state = Some(*state);
            self.want_frame();
        }
        if event.kind == HostEventKind::WokenByThread && take_in_answers() {
            self.want_frame();
        }
        let mut outcome = self.tree.offer_to_wrapped(&event);
        let mut action = None;
        if let HostEventKind::Pointer(pointer) = &event.kind {
            let pressed = self.route_pointer(pointer);
            if outcome == EventOutcome::Ignored {
                action = pressed;
            }
        }
        if outcome == EventOutcome::Ignored && action.is_none() {
            action = (self.other_events)(self.model(), &event);
        }
        if let Some(action) = action {
            self.apply_action(action);
            outcome = EventOutcome::Handled;
        }
        if revision() != revision_before {
            self.want_frame();
        }
        outcome
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.frame_time.set(request.time);
        self.tree.advance_wrapped(request.time);
        let state = self
            .state
            .expect("the host starts the app before asking for a frame");
        self.lay_out(state.area.size);
        self.scale.set(state.area.scale.0);
        let origin = Point::new(0.0, 0.0);
        let frame = FrameDrawing {
            scale: state.area.scale.0,
            scale_stamp: self.scale.changed_at(),
            shown_area: Rect::new(origin, state.area.size),
        };
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::Group(self.tree.group(
            &frame,
            origin,
            &mut LayerContent::new(origin),
        )));
        self.drawn_again.clear();
        self.tree.gather_drawn_again(&mut self.drawn_again);
        if check_switch() == CheckSwitch::On
            && let Err(failure) =
                check_layer_keys(&display_list).and_then(|()| self.tree.check_layer_items(None))
        {
            panic!("{failure}");
        }
        if let Err(missed) = check_derived_values() {
            panic!("{missed}");
        }
        if !self.tree.is_still() {
            self.want_frame();
        }
        Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
            paste_control: None,
            over_selection: DisplayList::new(),
        }
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.tree.text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.tree.hit_kind_at(point).unwrap_or(HitKind::Background)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        let mut wrapped_requests = Vec::new();
        self.tree.drain_wrapped(&mut wrapped_requests);
        for request in wrapped_requests {
            if request == HostRequest::Frame {
                self.want_frame();
            } else {
                self.requests.push(request);
            }
        }
        requests.append(&mut self.requests);
    }
}

impl<M, V: Copy, A: Clone + Send + 'static> DescribesControls for KitApp<M, V, A> {
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.tree.describe_wrapped(&mut descriptions);
        descriptions
    }
}
