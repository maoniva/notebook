use drawing::{Colour, DisplayItem, DisplayList, GlyphRun, Path, PathStep, RoundedRectShadow};
use geometry::{Point, Rect};
use host_contract::Frame;

use crate::support::drawn;

fn number(number: f32) -> String {
    let hundredths = (number * 100.0).round() / 100.0;
    hundredths.to_string()
}

fn at_point(point: Point) -> String {
    format!("{},{}", number(point.x), number(point.y))
}

fn rect_in_words(rect: Rect) -> String {
    let (width, height) = (number(rect.size.width), number(rect.size.height));
    format!("{} {width}x{height}", at_point(rect.origin))
}

fn colour_in_words(colour: Colour) -> String {
    let Colour {
        red,
        green,
        blue,
        alpha,
    } = colour;
    format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
}

fn rounded_in_words(rect: Rect, corner_radius: f32) -> String {
    format!("{} radius {}", rect_in_words(rect), number(corner_radius))
}

fn shadow_in_words(shadow: &RoundedRectShadow) -> String {
    format!(
        "shadow {} drop {} blur {} {}",
        rounded_in_words(shadow.rect, shadow.corner_radius),
        number(shadow.drop),
        number(shadow.blur_deviation),
        colour_in_words(shadow.colour)
    )
}

fn path_in_words(path: &Path) -> String {
    let ends: Vec<String> = path
        .steps()
        .iter()
        .map(|step| match step {
            PathStep::MoveTo(to) | PathStep::LineTo(to) | PathStep::CubicTo(_, _, to) => {
                at_point(*to)
            }
        })
        .collect();
    ends.join(" ")
}

fn glyphs_in_words(run: &GlyphRun) -> String {
    let first = run.glyphs[0].place;
    let at = Point::new(run.origin.x + first.x, run.origin.y + first.y);
    format!(
        "{} glyphs {} {}",
        run.glyphs.len(),
        at_point(at),
        colour_in_words(run.colour)
    )
}

fn holding(holder: String, items: &DisplayList) -> Vec<String> {
    let inside = drawn_in_words(items);
    std::iter::once(holder)
        .chain(inside.into_iter().map(|line| format!("  {line}")))
        .collect()
}

fn item_in_words(item: &DisplayItem) -> Vec<String> {
    let line = match item {
        DisplayItem::FillRoundedRect {
            rect,
            corner_radius,
            colour,
        } => format!(
            "rounded {} {}",
            rounded_in_words(*rect, *corner_radius),
            colour_in_words(*colour)
        ),
        DisplayItem::FillRect { rect, colour } => {
            format!("rect {} {}", rect_in_words(*rect), colour_in_words(*colour))
        }
        DisplayItem::RoundedRectShadow(shadow) => shadow_in_words(shadow),
        DisplayItem::StrokeRoundedRect {
            rect,
            corner_radius,
            width,
            colour,
        } => format!(
            "stroke rounded {} width {} {}",
            rounded_in_words(*rect, *corner_radius),
            number(*width),
            colour_in_words(*colour)
        ),
        DisplayItem::StrokePath {
            path,
            width,
            colour,
        } => format!(
            "stroke {} width {} {}",
            path_in_words(path),
            number(*width),
            colour_in_words(*colour)
        ),
        DisplayItem::GlyphRun(run) => glyphs_in_words(run),
        DisplayItem::Clip {
            rect,
            corner_radius,
            items,
        } => {
            let holder = format!("clip {}", rounded_in_words(*rect, *corner_radius));
            return holding(holder, items);
        }
        other => panic!("a bar draws no {other:?}"),
    };
    vec![line]
}

/// Each item of a display list in words, what a clip or a group holds indented under it.
pub fn drawn_in_words(items: &DisplayList) -> Vec<String> {
    items.items().iter().flat_map(item_in_words).collect()
}

/// What a frame draws inside its one bar's capsule, in words.
pub fn drawn_inside_the_bar(frame: &Frame) -> Vec<String> {
    drawn(frame)
        .items()
        .iter()
        .find_map(|item| match item {
            DisplayItem::Clip { items, .. } => Some(drawn_in_words(items)),
            _ => None,
        })
        .expect("a bar clips its items to its capsule")
}

#[track_caller]
pub fn check_words(lines: &[String], expected: &[&str]) {
    assert_eq!(lines, expected);
}
