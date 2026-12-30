use drawing::Colour;
use geometry::Rect;
use host_contract::{Appearance, Frame, SheetArea};
use interface_kit::ControlDescription;

use crate::drawn_items::{DrawnShape, SAME_PLACE_SLACK, drawn_items, drawn_items_in_sheet};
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
    let rings = rings_in_either_appearance_where_it_lies(frame, control)?;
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
    let rings_in_theme_colour_in_words: Vec<String> = rings
        .iter()
        .filter(|ring| ring.colour == ring_colour)
        .map(|ring| rect_words(ring.bounds))
        .collect();
    if rings_in_theme_colour_in_words.is_empty() {
        return Err(format!("{expected}, but the last frame drew none"));
    }
    Err(format!(
        "{expected}, but the last frame drew it around {}",
        rings_in_theme_colour_in_words.join(" and ")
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
    if !colours_of_rings_around(
        &rings_in_either_appearance_where_it_lies(frame, control)?,
        control,
    )
    .is_empty()
    {
        return Err(format!(
            "expected no focus ring drawn around {name} at {}, but the last frame drew one",
            rect_words(control)
        ));
    }
    Ok(())
}

struct DrawnRing {
    bounds: Rect,
    pen_width: f32,
    colour: Colour,
}

fn rings_in_either_appearance_where_it_lies(
    frame: &Frame,
    control: Rect,
) -> Result<Vec<DrawnRing>, String> {
    let items = if SheetArea::is_place_of(control.origin) {
        drawn_items_in_sheet(frame).ok_or_else(|| {
            "expected to read a focus ring in the sheet, but the last frame drew no sheet"
                .to_owned()
        })?
    } else {
        drawn_items(frame)
    };
    let ring_colours = [Appearance::Light, Appearance::Dark].map(|each| themes(each).1.focus_ring);
    Ok(items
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
        .collect())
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
