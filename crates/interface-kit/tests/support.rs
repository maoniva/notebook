use geometry::Point;
use host_contract::{
    App, EventOutcome, HostEventKind, Key, KeyEvent, KeyState, Modifiers, NamedKey, PointerButton,
    PointerEvent, PointerId, PointerKind, PointerPhase,
};
use host_shared::offer_thread_working_time_to_time_limit;
use interface_kit::{Button, KitApp, KitParts, Letters, Row, Theme};
use text_layout::{Fonts, TextStyle};

pub fn buttons_of(labels: &[&str]) -> Vec<Button> {
    let mut fonts = Fonts::bundled();
    labels
        .iter()
        .map(|label| {
            let letters = Letters {
                text: label,
                style: TextStyle::PLAIN,
            };
            Button::lettered(&mut fonts, label, letters, &Theme::LIGHT)
        })
        .collect()
}

pub fn row_of(labels: &[&str]) -> Row {
    Row::new(buttons_of(labels), Theme::LIGHT)
}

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
