use std::fmt::Write as _;

use drawing::Colour;
use geometry::{Point, Rect, Size};
use host_contract::{Appearance, Frame, PointerKind};

use crate::drawn_items::{
    DrawnFont, DrawnItem, DrawnShape, DrawnText, SAME_PLACE_SLACK, drawn_items,
};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// `expect drawn in`: the items a frame draws that meet a rectangle, in drawing order.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnIn {
    pub rect: Rect,
    pub items: Vec<ExpectedItem>,
    pub no_others: bool,
}

/// A drawn item as a script writes it, its colour by a theme's name or by its channels.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedItem {
    pub shape: DrawnShape,
    pub colour: ColourWords,
    pub bounds: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourWords {
    Named(&'static str),
    Channels(Colour),
}

#[derive(Clone, Copy)]
enum ShapeWords {
    Fill,
    FillFadingDown,
    FillFadingUp,
    RoundedRect,
    Shadow,
    Stroke,
    FilledPath,
    Text,
}

const SHAPE_WORDS: &[(&str, ShapeWords)] = &[
    ("fill", ShapeWords::Fill),
    ("fill fading down", ShapeWords::FillFadingDown),
    ("fill fading up", ShapeWords::FillFadingUp),
    ("rounded rect", ShapeWords::RoundedRect),
    ("shadow", ShapeWords::Shadow),
    ("stroke", ShapeWords::Stroke),
    ("filled path", ShapeWords::FilledPath),
    ("text", ShapeWords::Text),
];

type ThemeColour = fn(&notebook_drawing::Theme, &interface_kit::Theme) -> Colour;

const COLOUR_NAMES_IN_THE_ORDER_A_FAILURE_PREFERS: &[(&str, ThemeColour)] = &[
    ("paper", |notebook, _| notebook.paper),
    ("ink", |notebook, _| notebook.ink),
    ("checked ink", |notebook, _| notebook.checked_ink),
    ("highlight", |notebook, _| notebook.highlight),
    ("separator", |notebook, _| notebook.separator),
    ("selection", |notebook, _| notebook.selection),
    ("found word", |notebook, _| notebook.found_word),
    ("misspelled word", |notebook, _| notebook.misspelled_word),
    ("row edge", |_, kit| kit.row_edge),
    ("row fill", |_, kit| kit.row_fill),
    ("floating control fill", |_, kit| {
        kit.for_pointer(PointerKind::Finger).floating_control_fill
    }),
    ("row shadow", |_, kit| kit.row_shadow),
    ("menu highlight fill", |_, kit| kit.menu_highlight_fill),
    ("on fill", |_, kit| kit.on_fill),
    ("held fill", |_, kit| kit.held_fill),
    ("divider", |_, kit| kit.divider),
    ("segment track", |_, kit| kit.segment_track),
    ("segment on fill", |_, kit| kit.segment_on_fill),
    ("slider fill", |_, kit| kit.slider_fill),
    ("focus ring", |_, kit| kit.focus_ring),
    ("disabled ink", |_, kit| kit.disabled_ink),
    ("label highlight", |_, kit| kit.label_highlight),
    ("marked row fill", |_, kit| kit.marked_row_fill),
    ("list row outline", |_, kit| kit.list_row_outline),
    ("secondary ink", |_, kit| kit.secondary_ink),
    ("panel fill", |_, kit| kit.panel_fill),
    ("destructive", |_, kit| kit.destructive),
    ("on destructive", |_, kit| kit.on_destructive),
    ("field fill", |_, kit| kit.field_fill),
    ("text selection", |_, kit| kit.text_selection),
    ("scrim", |_, kit| kit.scrim),
    ("panel shadow", |_, kit| kit.panel_shadow),
];

fn theme_colour(name: &str, appearance: Appearance) -> Result<Colour, String> {
    let (notebook, kit) = themes(appearance);
    COLOUR_NAMES_IN_THE_ORDER_A_FAILURE_PREFERS
        .iter()
        .find(|(named, _)| *named == name)
        .map(|(_, colour)| colour(&notebook, &kit))
        .ok_or_else(|| format!("no theme names a colour \"{name}\""))
}

/// The notebook's theme and the kit's in `appearance`.
pub const fn themes(appearance: Appearance) -> (notebook_drawing::Theme, interface_kit::Theme) {
    match appearance {
        Appearance::Light => (notebook_drawing::Theme::LIGHT, interface_kit::Theme::LIGHT),
        Appearance::Dark => (notebook_drawing::Theme::DARK, interface_kit::Theme::DARK),
    }
}

fn colour_words(colour: Colour, appearance: Appearance) -> String {
    let (notebook, kit) = themes(appearance);
    COLOUR_NAMES_IN_THE_ORDER_A_FAILURE_PREFERS
        .iter()
        .find(|(_, named)| named(&notebook, &kit) == colour)
        .map_or_else(|| hex(colour), |(name, _)| (*name).to_owned())
}

fn hex(colour: Colour) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        colour.red, colour.green, colour.blue, colour.alpha
    )
}

/// Checks that the items `frame` draws that meet `expected.rect` are those it lists, in order, among others unless
/// it says there are none.
pub fn check_drawn_in(
    frame: Option<&Frame>,
    appearance: Appearance,
    expected: &DrawnIn,
) -> Result<(), String> {
    let written_expectation = written_drawn_in(expected.rect, &written_expected(expected));
    let frame = frame
        .ok_or_else(|| format!("expected {written_expectation}, but no frame has been drawn"))?;
    let drawn: Vec<DrawnItem> = drawn_items(frame)
        .into_iter()
        .filter(|item| item.bounds.overlap(expected.rect).is_some())
        .collect();
    let resolved = resolved(&expected.items, appearance)?;
    let listed = if expected.no_others {
        drawn.len() == resolved.len() && drawn.iter().zip(&resolved).all(|(a, b)| alike(a, b))
    } else {
        is_in_order_among(&resolved, &drawn)
    };
    if listed {
        return Ok(());
    }
    let written_drawn: Vec<String> = drawn
        .iter()
        .map(|item| written_item(item, appearance))
        .collect();
    Err(format!(
        "expected {written_expectation}, but the last frame drew what this line says: expect {}",
        written_drawn_in(expected.rect, &whole_list(&written_drawn))
    ))
}

fn written_expected(expected: &DrawnIn) -> String {
    let items: Vec<String> = expected
        .items
        .iter()
        .map(|item| {
            let colour = match item.colour {
                ColourWords::Named(name) => name.to_owned(),
                ColourWords::Channels(colour) => hex(colour),
            };
            written_shape(&item.shape, &colour, item.bounds)
        })
        .collect();
    if expected.no_others {
        whole_list(&items)
    } else {
        items.join(", ")
    }
}

fn whole_list(items: &[String]) -> String {
    if items.is_empty() {
        return "nothing".to_owned();
    }
    format!("{} and no others", items.join(", "))
}

fn written_drawn_in(rect: Rect, items: &str) -> String {
    format!("drawn in {} {items}", written_rect(rect))
}

fn resolved(items: &[ExpectedItem], appearance: Appearance) -> Result<Vec<DrawnItem>, String> {
    items
        .iter()
        .map(|item| {
            let colour = match item.colour {
                ColourWords::Channels(colour) => colour,
                ColourWords::Named(name) => theme_colour(name, appearance)?,
            };
            Ok(DrawnItem {
                shape: item.shape.clone(),
                colour,
                bounds: item.bounds,
            })
        })
        .collect()
}

fn is_in_order_among(expected: &[DrawnItem], drawn: &[DrawnItem]) -> bool {
    let mut drawn = drawn.iter();
    expected
        .iter()
        .all(|wanted| drawn.any(|item| alike(wanted, item)))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= SAME_PLACE_SLACK
}

fn alike(a: &DrawnItem, b: &DrawnItem) -> bool {
    a.colour == b.colour
        && a.bounds.near(b.bounds, SAME_PLACE_SLACK)
        && alike_shapes(&a.shape, &b.shape)
}

fn alike_shapes(a: &DrawnShape, b: &DrawnShape) -> bool {
    match (a, b) {
        (DrawnShape::Fill, DrawnShape::Fill)
        | (DrawnShape::FillFadingDown, DrawnShape::FillFadingDown)
        | (DrawnShape::FillFadingUp, DrawnShape::FillFadingUp)
        | (DrawnShape::FilledPath, DrawnShape::FilledPath) => true,
        (
            DrawnShape::RoundedRect { corner_radius: a },
            DrawnShape::RoundedRect { corner_radius: b },
        )
        | (DrawnShape::Stroke { width: a }, DrawnShape::Stroke { width: b }) => near(*a, *b),
        (
            DrawnShape::Shadow {
                corner_radius,
                drop,
                blur_deviation,
            },
            DrawnShape::Shadow {
                corner_radius: other_radius,
                drop: other_drop,
                blur_deviation: other_blur,
            },
        ) => {
            near(*corner_radius, *other_radius)
                && near(*drop, *other_drop)
                && near(*blur_deviation, *other_blur)
        }
        (DrawnShape::Text(a), DrawnShape::Text(b)) => {
            a.font.name == b.font.name
                && a.font.axes.len() == b.font.axes.len()
                && a.font.axes.iter().zip(&b.font.axes).all(
                    |((tag, value), (other_tag, other_value))| {
                        tag == other_tag && near(*value, *other_value)
                    },
                )
                && near(a.font_size, b.font_size)
                && near(a.baseline, b.baseline)
        }
        _ => false,
    }
}

/// `item` as `expect drawn in` writes it, its colour named by the theme of `appearance` where it names one.
pub fn written_item(item: &DrawnItem, appearance: Appearance) -> String {
    written_shape(
        &item.shape,
        &colour_words(item.colour, appearance),
        item.bounds,
    )
}

fn written_shape(shape: &DrawnShape, colour: &str, bounds: Rect) -> String {
    let rect = written_rect(bounds);
    match shape {
        DrawnShape::Fill => format!("fill {colour} {rect}"),
        DrawnShape::FillFadingDown => format!("fill fading down {colour} {rect}"),
        DrawnShape::FillFadingUp => format!("fill fading up {colour} {rect}"),
        DrawnShape::RoundedRect { corner_radius } => {
            format!(
                "rounded rect {colour} {rect} radius {}",
                number(*corner_radius)
            )
        }
        DrawnShape::Shadow {
            corner_radius,
            drop,
            blur_deviation,
        } => format!(
            "shadow {colour} {rect} radius {} drop {} blur {}",
            number(*corner_radius),
            number(*drop),
            number(*blur_deviation)
        ),
        DrawnShape::Stroke { width } => format!("stroke {colour} {rect} width {}", number(*width)),
        DrawnShape::FilledPath => format!("filled path {colour} {rect}"),
        DrawnShape::Text(text) => {
            let mut written = format!("text {colour} {rect} \"{}\"", text.font.name);
            for (tag, value) in &text.font.axes {
                let _ = write!(written, " {tag} {}", number(*value));
            }
            let _ = write!(
                written,
                " size {} baseline {}",
                number(text.font_size),
                number(text.baseline)
            );
            written
        }
    }
}

/// `rect` as a script writes one: `<x> <y> <w> by <h>`.
pub fn written_rect(rect: Rect) -> String {
    format!(
        "{} {} {} by {}",
        number(rect.origin.x),
        number(rect.origin.y),
        number(rect.size.width),
        number(rect.size.height)
    )
}

/// `value` rounded to hundredths, with no trailing zeros.
pub fn number(value: f32) -> String {
    let written = format!("{value:.2}");
    let trimmed = written.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        return "0".to_owned();
    }
    trimmed.to_owned()
}

pub fn read_rect(values: &mut Values) -> Result<Rect, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    Ok(Rect::new(Point::new(x, y), Size::new(width, height)))
}

fn read_colour(values: &mut Values) -> Result<ColourWords, String> {
    if let Some(word) = values.peek().filter(|word| word.text.starts_with('#')) {
        values.word("a colour")?;
        return channels(&word.text).map(ColourWords::Channels);
    }
    let names: Vec<(&str, &'static str)> = COLOUR_NAMES_IN_THE_ORDER_A_FAILURE_PREFERS
        .iter()
        .map(|(name, _)| (*name, *name))
        .collect();
    values
        .one_of("a theme's colour, or #rrggbbaa", &names)
        .map(ColourWords::Named)
}

fn channels(word: &str) -> Result<Colour, String> {
    let digits = word.trim_start_matches('#');
    let channel = |at: usize| {
        digits
            .get(at..at + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
    };
    match (digits.len(), channel(0), channel(2), channel(4), channel(6)) {
        (8, Some(red), Some(green), Some(blue), Some(alpha)) => Ok(Colour {
            red,
            green,
            blue,
            alpha,
        }),
        _ => Err(format!(
            "expected a colour as #rrggbbaa, but found \"{word}\""
        )),
    }
}

fn read_item(values: &mut Values) -> Result<ExpectedItem, String> {
    let shape_words = values.one_of(
        "fill, fill fading down, fill fading up, rounded rect, shadow, stroke, filled path or text",
        SHAPE_WORDS,
    )?;
    let colour = read_colour(values)?;
    let bounds = read_rect(values)?;
    let shape = match shape_words {
        ShapeWords::Fill => DrawnShape::Fill,
        ShapeWords::FillFadingDown => DrawnShape::FillFadingDown,
        ShapeWords::FillFadingUp => DrawnShape::FillFadingUp,
        ShapeWords::RoundedRect => DrawnShape::RoundedRect {
            corner_radius: measure(values, "radius")?,
        },
        ShapeWords::Shadow => DrawnShape::Shadow {
            corner_radius: measure(values, "radius")?,
            drop: measure(values, "drop")?,
            blur_deviation: measure(values, "blur")?,
        },
        ShapeWords::Stroke => DrawnShape::Stroke {
            width: measure(values, "width")?,
        },
        ShapeWords::FilledPath => DrawnShape::FilledPath,
        ShapeWords::Text => DrawnShape::Text(read_text(values)?),
    };
    Ok(ExpectedItem {
        shape,
        colour,
        bounds,
    })
}

fn measure(values: &mut Values, word: &str) -> Result<f32, String> {
    values.exactly(word)?;
    values.number(&format!("a {word} in pixels"))
}

fn read_text(values: &mut Values) -> Result<DrawnText, String> {
    let name = values.word("a font's full name in quotes")?;
    if !name.quoted {
        return Err(format!(
            "expected a font's full name in quotes, but found \"{}\"",
            name.text
        ));
    }
    let mut axes = Vec::new();
    while !values.next_is("size") {
        let tag = values.word("a variation axis's tag, or \"size\"")?;
        axes.push((tag.text.clone(), values.number("the axis's value")?));
    }
    values.exactly("size")?;
    let font_size = values.number("a font size in pixels")?;
    values.exactly("baseline")?;
    let baseline = values.number("a baseline in pixels")?;
    Ok(DrawnText {
        font: DrawnFont {
            name: name.text.clone(),
            axes,
        },
        font_size,
        baseline,
    })
}

fn read_drawn_in(values: &mut Values) -> Result<Step, String> {
    let rect = read_rect(values)?;
    if values.next_is("nothing") {
        values.exactly("nothing")?;
        return Ok(Step::Expect(Expectation::DrawnIn(DrawnIn {
            rect,
            items: Vec::new(),
            no_others: true,
        })));
    }
    let mut items = vec![read_item(values)?];
    while values.next_is(",") {
        values.exactly(",")?;
        items.push(read_item(values)?);
    }
    let no_others = values.next_is("and");
    if no_others {
        for word in ["and", "no", "others"] {
            values.exactly(word)?;
        }
    }
    Ok(Step::Expect(Expectation::DrawnIn(DrawnIn {
        rect,
        items,
        no_others,
    })))
}

/// The step that lists what a frame draws in a rectangle, read beside the others.
pub const DRAWN_IN_STEPS: &[(&str, ReadStep)] = &[("expect drawn in", read_drawn_in)];
