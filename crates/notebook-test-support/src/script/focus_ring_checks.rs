use drawing::Colour;
use geometry::Rect;
use host_contract::{Appearance, Frame};
use interface_kit::ControlDescription;

use crate::drawn_items::{DrawnShape, SAME_PLACE_SLACK, drawn_items};
use crate::script::described_steps::ControlName;
use crate::script::drawn_in_steps::themes;
use crate::script::run::described_checks::{check_focus_on, one_control, rect_words};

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
    let ring_colour = themes(appearance).1.focus_ring;
    let rings = rings_in_either_appearance(frame);
    match colours_of_rings_around(&rings, control).as_slice() {
        [colour] if *colour == ring_colour => return Ok(()),
        [_] => {
            return Err(format!(
                "{expected} in the theme's colour, but the last frame drew it in another appearance's"
            ));
        }
        [] => {}
        several => {
            return Err(format!(
                "{expected} once, but the last frame drew it {} times",
                several.len()
            ));
        }
    }
    let rings_in_theme_colour: Vec<(Rect, f32)> = rings
        .into_iter()
        .filter(|&(_, _, colour)| colour == ring_colour)
        .map(|(ring, width, _)| (ring, width))
        .collect();
    if rings_in_theme_colour.is_empty() {
        return Err(format!("{expected}, but the last frame drew none"));
    }
    let drawn: Vec<String> = rings_in_theme_colour
        .iter()
        .map(|&(ring, _)| rect_words(ring))
        .collect();
    Err(format!(
        "{expected}, but the last frame drew it around {}",
        drawn.join(" and ")
    ))
}

pub(in crate::script) fn check_focus_not_drawn(
    described: &[ControlDescription],
    name: &ControlName,
    frame: Option<&Frame>,
) -> Result<(), String> {
    check_focus_on(described, name)?;
    let control = one_control(described, name)?.rect;
    let Some(frame) = frame else {
        return Err(format!(
            "expected no focus ring drawn around {name}, but no frame was drawn"
        ));
    };
    if !colours_of_rings_around(&rings_in_either_appearance(frame), control).is_empty() {
        return Err(format!(
            "expected no focus ring drawn around {name} at {}, but the last frame drew one",
            rect_words(control)
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct DrawnRing {
    bounds: Rect,
    pen_width: f32,
    colour: Colour,
}

fn rings_in_either_appearance(frame: &Frame) -> Vec<DrawnRing> {
    let ring_colours = [Appearance::Light, Appearance::Dark].map(|each| themes(each).1.focus_ring);
    drawn_items(frame)
        .into_iter()
        .filter(|item| ring_colours.contains(&item.colour))
        .filter_map(|item| match item.shape {
            DrawnShape::Stroke { width } => Some(DrawnRing {
                bounds: item.bounds,
                pen_width: width,
                colour: item.colour,
            }),
            _ => None,
        })
        .collect()
}

fn colours_of_rings_around(rings: &[DrawnRing], control: Rect) -> Vec<Colour> {
    rings
        .iter()
        .filter(|ring| ring_lies_within_its_pen_of(ring.bounds, ring.pen_width, control))
        .map(|ring| ring.colour)
        .collect()
}

fn ring_lies_within_its_pen_of(ring: Rect, width: f32, control: Rect) -> bool {
    let near = |drawn: f32, edge: f32| (drawn - edge).abs() <= width + SAME_PLACE_SLACK;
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
