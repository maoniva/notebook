use geometry::Point;
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use interface_kit::{Button, Letters, Row, Theme};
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
