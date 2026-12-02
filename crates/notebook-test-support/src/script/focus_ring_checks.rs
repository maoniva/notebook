use geometry::Rect;
use host_contract::{Appearance, Frame};
use interface_kit::ControlDescription;

use crate::drawn_items::{DrawnShape, drawn_items};
use crate::script::described_steps::ControlName;
use crate::script::drawn_in_steps::theme_colour;
use crate::script::run::described_checks::{check_focus_on, one_control, rect_words};

const COMPARED_TO: f32 = 0.005;

pub(in crate::script) fn check_focus_drawn(
    described: &[ControlDescription],
    name: &ControlName,
    frame: Option<&Frame>,
    appearance: Appearance,
) -> Result<(), String> {
    check_focus_on(described, name)?;
    let control = one_control(described, name)?.rect;
    let expected = format!(
        "expected the focus ring drawn around {name} at {}",
        rect_words(control)
    );
    let Some(frame) = frame else {
        return Err(format!("{expected}, but no frame was drawn"));
    };
    let ring_colour = theme_colour("focus ring", appearance);
    let rings: Vec<(Rect, f32)> = drawn_items(frame)
        .into_iter()
        .filter(|item| Some(item.colour) == ring_colour)
        .filter_map(|item| match item.shape {
            DrawnShape::Stroke { width } => Some((item.bounds, width)),
            _ => None,
        })
        .collect();
    if rings
        .iter()
        .any(|&(ring, width)| ring_lies_within_its_pen_of(ring, width, control))
    {
        return Ok(());
    }
    if rings.is_empty() {
        return Err(format!("{expected}, but the last frame drew none"));
    }
    let drawn: Vec<String> = rings.iter().map(|&(ring, _)| rect_words(ring)).collect();
    Err(format!(
        "{expected}, but the last frame drew it around {}",
        drawn.join(" and ")
    ))
}

fn ring_lies_within_its_pen_of(ring: Rect, width: f32, control: Rect) -> bool {
    let near = |drawn: f32, edge: f32| (drawn - edge).abs() <= width + COMPARED_TO;
    near(ring.origin.x, control.origin.x)
        && near(ring.origin.y, control.origin.y)
        && near(
            ring.origin.x + ring.size.width,
            control.origin.x + control.size.width,
        )
        && near(
            ring.origin.y + ring.size.height,
            control.origin.y + control.size.height,
        )
}
