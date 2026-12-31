use std::time::Duration;

use drawing::{Colour, DisplayItem, DisplayList, Group, PathStep};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, HostAbilities, HostEventKind, HostPlatform, HostRequest, HostState,
    Key, KeyEvent, KeyState, Menus, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, TextInputRequest,
};
use host_shared::offer_thread_working_time_to_time_limit;
use interface_kit::{DescribesControls, KitApp, KitParts, Theme, View};

use crate::bar_views::TestApp;
use crate::view_tree::{Action, Values, at, frame_at, started_app};

/// The props of a component that needs none.
#[derive(Clone, Copy)]
pub struct NoProps;

pub fn pointer(kind: PointerKind, phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind,
        phase,
        position: Point::new(x, y),
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
        told_late_by: Duration::ZERO,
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

/// The state of a host whose platform shows the menus, with an app area of `size`.
pub fn showing_platform_menus(size: Size) -> HostState {
    let mut state = crate::view_tree::state(size, 1.0);
    state.abilities.menus = Menus::Platform;
    state
}

/// A Linux host that shows menus of its platform's, which stand in for a platform's version of a component.
pub fn able_linux_host() -> HostState {
    showing_platform_menus(Size::new(300.0, 100.0))
}

/// The host of [`able_linux_host`] on an iPhone.
pub fn able_ios_host() -> HostState {
    let mut state = able_linux_host();
    state.abilities = HostAbilities {
        host_platform: HostPlatform::Ios,
        ..state.abilities
    };
    state
}

/// The host of [`able_linux_host`] on a Mac.
pub fn able_macos_host() -> HostState {
    let mut state = able_linux_host();
    state.abilities = HostAbilities {
        host_platform: HostPlatform::Macos,
        ..state.abilities
    };
    state
}

/// The labels of the controls an app describes, in order.
pub fn labels_shown(app: &impl DescribesControls) -> Vec<String> {
    app.control_descriptions()
        .as_slice()
        .iter()
        .map(|control| control.label.clone())
        .collect()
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

pub fn kit_app_offered_its_thread_s_working_time<
    M,
    V: Copy,
    A: Clone + Send + std::fmt::Debug + 'static,
>(
    parts: KitParts<M, V, A>,
) -> KitApp<M, V, A> {
    offer_thread_working_time_to_time_limit();
    KitApp::new(parts)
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

/// The top, `origin_y` further down, of the first filled rectangle in `items` whose colour `is_sought` accepts.
pub fn top_of_first_fill(
    items: &DisplayList,
    origin_y: f32,
    is_sought: &impl Fn(Colour) -> bool,
) -> Option<f32> {
    items.items().iter().find_map(|item| match item {
        DisplayItem::FillRect { rect, colour } if is_sought(*colour) => {
            Some(origin_y + rect.origin.y)
        }
        DisplayItem::Clip { items, .. } => top_of_first_fill(items, origin_y, is_sought),
        DisplayItem::Group(group) => {
            top_of_first_fill(&group.items, origin_y + group.offset.y, is_sought)
        }
        _ => None,
    })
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

/// Whether a display list holds nothing but empty groups.
pub fn draws_nothing(display_list: &DisplayList) -> bool {
    display_list.items().iter().all(|item| match item {
        DisplayItem::Group(group) => draws_nothing(&group.items),
        _ => false,
    })
}

/// The platform's paste controls a frame lays in the app area, from back to front.
pub fn paste_controls(frame: &host_contract::Frame) -> Vec<host_contract::LaidPlatformView> {
    let mut laid = slots_but_for_their_keys(&frame.display_list);
    laid.retain(|laid| laid.paste_control_colours().is_some());
    laid
}

/// The platform's views a display list lays, from back to front, each with [`SOME_KEY`] in place of its slot's key, for
/// a test that is about the rest.
pub fn slots_but_for_their_keys(
    display_list: &DisplayList,
) -> Vec<host_contract::LaidPlatformView> {
    let mut laid = display_list.slots();
    for laid in &mut laid {
        laid.key = SOME_KEY;
    }
    laid
}

/// The key [`slots_but_for_their_keys`] gives every slot.
pub const SOME_KEY: host_contract::SlotKey = host_contract::SlotKey(0);

/// The one leaf of an overlay that settles every input event, as a dialog does.
pub struct ModalLeaf;

impl<A> interface_kit::Leaf<A> for ModalLeaf {
    fn measure(&self) -> Size {
        Size::new(100.0, 40.0)
    }

    fn draw(&self, _: &interface_kit::DrawContext, _: &mut DisplayList) {}

    fn is_modal(&self) -> bool {
        true
    }
}

/// How far each group of `items` is moved from where it lies, the outer ones first, those in clips too.
pub fn gather_group_offsets(items: &DisplayList, offsets: &mut Vec<geometry::Vector>) {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                offsets.push(group.offset);
                gather_group_offsets(&group.items, offsets);
            }
            DisplayItem::Clip { items, .. } => gather_group_offsets(items, offsets),
            _ => {}
        }
    }
}

/// An app of `root` in an app area of 200 by 200, whose first frame is drawn.
pub fn started_and_drawn(root: fn(&Values) -> View<Action>) -> TestApp {
    let mut app = started_app(root, Size::new(200.0, 200.0), 1.0);
    app.draw_frame(frame_at(1));
    app
}

/// Tells `app` what the finger `id` did at `point`, `millis` after the clock began.
pub fn finger(app: &mut TestApp, id: u64, millis: u64, phase: PointerPhase, point: Point) {
    app.handle_event(at(
        millis,
        HostEventKind::Pointer(finger_event_of(id, phase, point.x, point.y)),
    ));
}
