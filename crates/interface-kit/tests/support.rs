use drawing::{Colour, DisplayItem, DisplayList, Group, Layer, PathStep};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    App, EventOutcome, Frame, HostEventKind, HostRequest, Key, KeyEvent, KeyState, Modifiers,
    NamedKey, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, TextInputRequest,
};
use host_shared::offer_thread_working_time_to_time_limit;
use interface_kit::{DrawContext, KitApp, KitParts, LayersOff, Length, Placing, Style, Theme};

/// The props of a component that needs none.
#[derive(Clone, Copy)]
pub struct NoProps;

pub const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

pub fn pointer(kind: PointerKind, phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind,
        phase,
        position: Point::new(x, y),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

pub fn finger_event_of(pointer_id: u64, phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(pointer_id),
        ..pointer(PointerKind::Finger, phase, x, y)
    }
}

pub fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    pointer(PointerKind::Mouse, phase, x, y)
}

/// A press and a release of the mouse at a point, a millisecond apart, and the frame after them.
pub fn click<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static>(
    app: &mut KitApp<M, V, A>,
    millis: u64,
    x: f32,
    y: f32,
) {
    mouse_at(app, millis, PointerPhase::Down, x, y);
    mouse_at(app, millis + 1, PointerPhase::Up, x, y);
    app.draw_frame(crate::view_tree::frame_at(millis + 2));
}

pub fn mouse_at<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static>(
    app: &mut KitApp<M, V, A>,
    millis: u64,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> EventOutcome {
    app.handle_event(crate::view_tree::at(
        millis,
        HostEventKind::Pointer(mouse(phase, x, y)),
    ))
}

pub fn key(app: &mut impl App, millis: u64, named: NamedKey) {
    app.handle_event(crate::view_tree::at(
        millis,
        HostEventKind::Key(KeyEvent {
            key: Key::Named(named),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    ));
}

pub fn press_key_with_text(
    app: &mut impl App,
    millis: u64,
    key: Key,
    text: &str,
    modifiers: Modifiers,
) -> EventOutcome {
    app.handle_event(crate::view_tree::at(
        millis,
        HostEventKind::Key(KeyEvent {
            key,
            state: KeyState::Pressed,
            repeat: false,
            modifiers,
            text: Some(text.to_owned()),
        }),
    ))
}

/// An app of `parts` with every kind of layer on.
pub fn kit_app_offered_its_thread_s_working_time<
    M,
    V: Copy,
    A: Clone + Send + std::fmt::Debug + 'static,
>(
    parts: KitParts<M, V, A>,
) -> KitApp<M, V, A> {
    kit_app_with_the_kit_s_own_layers(parts).with_layers_off(LayersOff::NONE)
}

/// As [`kit_app_offered_its_thread_s_working_time`], but with the kinds of layer off that the kit has taken off its list,
/// as an app has them.
pub fn kit_app_with_the_kit_s_own_layers<
    M,
    V: Copy,
    A: Clone + Send + std::fmt::Debug + 'static,
>(
    parts: KitParts<M, V, A>,
) -> KitApp<M, V, A> {
    offer_thread_working_time_to_time_limit();
    KitApp::new(parts)
}

/// The colour [`fill_box`] fills with.
pub const FILLED_BOX_COLOUR: Colour = Colour::opaque(10, 20, 30);

/// Fills the whole of a view.
pub fn fill_box(context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour: FILLED_BOX_COLOUR,
    });
}

fn flattened(items: &DisplayList, into: &mut DisplayList) {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                let mut inside = DisplayList::new();
                flattened(&group.items, &mut inside);
                let moved = inside.moved_by(group.offset);
                if group.opacity < u8::MAX {
                    into.push(DisplayItem::Group(Group::new(moved).faded(group.opacity)));
                } else {
                    for item in moved.items() {
                        into.push(item.clone());
                    }
                }
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => {
                let mut inside = DisplayList::new();
                flattened(items, &mut inside);
                into.push(DisplayItem::Clip {
                    rect: *rect,
                    corner_radius: *corner_radius,
                    items: inside,
                });
            }
            other => into.push(other.clone()),
        }
    }
}

pub fn drawn(frame: &Frame) -> DisplayList {
    let mut items = DisplayList::new();
    flattened(&frame.display_list, &mut items);
    items
}

/// Each layer group a frame holds, in drawing order, with its group's offset from the group around it.
pub fn drawn_layers(frame: &Frame) -> Vec<(Vector, Layer)> {
    let mut layers = Vec::new();
    gather_layers(&frame.display_list, &mut layers);
    layers
}

fn gather_layers(items: &DisplayList, layers: &mut Vec<(Vector, Layer)>) {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                layers.extend(group.layer.map(|layer| (group.offset, layer)));
                gather_layers(&group.items, layers);
            }
            DisplayItem::Clip { items, .. } => gather_layers(items, layers),
            _ => {}
        }
    }
}

/// The outline the pen follows of each focus ring a frame draws in the light theme.
pub fn outlines_of_focus_rings(frame: &Frame) -> Vec<Rect> {
    focus_ring_outlines_in(&drawn(frame))
}

fn focus_ring_outlines_in(items: &DisplayList) -> Vec<Rect> {
    let mut outlines = Vec::new();
    for item in items.items() {
        match item {
            DisplayItem::StrokePath { path, colour, .. } if *colour == Theme::LIGHT.focus_ring => {
                let mut points = path.steps().iter().map(|step| match step {
                    PathStep::MoveTo(to) | PathStep::LineTo(to) | PathStep::CubicTo(_, _, to) => {
                        *to
                    }
                });
                let first = points.next().expect("a ring is a path of some steps");
                let (top_left, bottom_right) = points.fold((first, first), |(least, most), to| {
                    (
                        Point::new(least.x.min(to.x), least.y.min(to.y)),
                        Point::new(most.x.max(to.x), most.y.max(to.y)),
                    )
                });
                outlines.push(Rect::new(
                    top_left,
                    Size::new(bottom_right.x - top_left.x, bottom_right.y - top_left.y),
                ));
            }
            DisplayItem::Group(group) => outlines.extend(focus_ring_outlines_in(&group.items)),
            DisplayItem::Clip { items, .. } => outlines.extend(focus_ring_outlines_in(items)),
            _ => {}
        }
    }
    outlines
}

/// Each start and stop of the host's text input among `requests`, in order.
pub fn text_input_requests(requests: &[HostRequest]) -> Vec<&'static str> {
    requests
        .iter()
        .filter_map(|request| match request {
            HostRequest::TextInput(TextInputRequest::Start { .. }) => Some("start"),
            HostRequest::TextInput(TextInputRequest::Stop) => Some("stop"),
            _ => None,
        })
        .collect()
}
