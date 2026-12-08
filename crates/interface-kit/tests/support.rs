use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_shared::thread_working_time;
use interface_kit::{Button, KitApp, KitParts, Letters, Row, Theme};
use reactive_values::offer_time_limit_clock;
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

pub fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    pointer(PointerKind::Mouse, phase, x, y)
}

pub fn kit_app_on_a_thread_timed_by_its_work<
    M,
    V: Copy,
    A: Clone + Send + std::fmt::Debug + 'static,
>(
    parts: KitParts<M, V, A>,
) -> KitApp<M, V, A> {
    offer_time_limit_clock(thread_working_time);
    KitApp::new(parts)
}
