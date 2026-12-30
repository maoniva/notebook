use drawing::{Colour, PasteControlColours};
use geometry::{Point, Rect, Scaling};
use host_contract::{
    App, ClippedPlace, EventOutcome, LaidPlatformView, PasteControl, RoundedClip, SheetArea,
};
use host_test::TestHost;

use crate::script::drawn_in_steps::read_rect;
use crate::script::slot_steps::{
    LaidSlots, PlatformViewsExpectation, SlotsIn, laid_by, read_slots_in,
};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::toolbar_steps::{ToolbarStep, read_scaling, said_scaling, scalings_match};
use crate::script::words::Values;

/// What a script expects of the platform's paste control the last frame lays in one area, the topmost where it lays
/// more than one.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedPasteControl {
    pub slots_in: SlotsIn,
    pub expected: PasteControlExpectation,
}

/// One thing a script expects of the platform's paste control.
#[derive(Clone, Debug, PartialEq)]
pub enum PasteControlExpectation {
    NotLaid,
    Place(ClippedPlace),
    Colours(PasteControlColours),
    Opacity { opacity: u8, takes_presses: bool },
    Scaling(Scaling),
}

/// The steps about the platform's paste control.
pub const PASTE_CONTROL_STEPS: &[(&str, ReadStep)] = &[
    ("expect paste control", |values| {
        let slots_in = read_slots_in(values)?;
        Ok(expecting(slots_in, read_expectation(values)?))
    }),
    ("expect no paste control", |values| {
        Ok(expecting(
            read_slots_in(values)?,
            PasteControlExpectation::NotLaid,
        ))
    }),
    ("platform paste control pressed", |values| {
        Ok(Step::Toolbar(ToolbarStep::PressPlatformPasteControl(
            read_slots_in(values)?,
        )))
    }),
];

const fn expecting(slots_in: SlotsIn, expected: PasteControlExpectation) -> Step {
    let expected = ExpectedPasteControl { slots_in, expected };
    Step::Expect(Expectation::PlatformViews(
        PlatformViewsExpectation::PasteControl(expected),
    ))
}

fn read_expectation(values: &mut Values<'_>) -> Result<PasteControlExpectation, String> {
    let read = values.one_of(
        "at, ink, opacity or scale",
        &[
            ("at", read_place as ReadExpectation),
            ("ink", read_colours),
            ("opacity", read_opacity),
            ("scale", |values| {
                read_scaling(values).map(PasteControlExpectation::Scaling)
            }),
        ],
    )?;
    read(values)
}

type ReadExpectation = fn(&mut Values<'_>) -> Result<PasteControlExpectation, String>;

fn read_place(values: &mut Values<'_>) -> Result<PasteControlExpectation, String> {
    let rect = read_rect(values)?;
    let mut clips = Vec::new();
    if values.next_is("unclipped") {
        values.exactly("unclipped")?;
    } else {
        values.exactly("clipped")?;
        values.exactly("to")?;
        clips.push(read_clip(values)?);
        while values.next_is("and") {
            values.exactly("and")?;
            clips.push(read_clip(values)?);
        }
    }
    Ok(PasteControlExpectation::Place(ClippedPlace { rect, clips }))
}

fn read_clip(values: &mut Values<'_>) -> Result<RoundedClip, String> {
    let rect = read_rect(values)?;
    values.exactly("rounded")?;
    let corner_radius = values.number("a corner radius in pixels")?;
    Ok(RoundedClip {
        rect,
        corner_radius,
    })
}

fn read_colours(values: &mut Values<'_>) -> Result<PasteControlExpectation, String> {
    let ink = read_colour(values)?;
    values.exactly("on")?;
    let fill = read_colour(values)?;
    let colours = PasteControlColours { ink, fill };
    Ok(PasteControlExpectation::Colours(colours))
}

fn read_colour(values: &mut Values<'_>) -> Result<Colour, String> {
    let mut channel = || values.number("a channel from 0 to 255");
    Ok(Colour {
        red: channel()?,
        green: channel()?,
        blue: channel()?,
        alpha: channel()?,
    })
}

fn read_opacity(values: &mut Values<'_>) -> Result<PasteControlExpectation, String> {
    let opacity = values.number("an opacity from 0 to 255")?;
    values.exactly("taking")?;
    let takes_presses = !values.next_is("no");
    if !takes_presses {
        values.exactly("no")?;
    }
    values.exactly("presses")?;
    Ok(PasteControlExpectation::Opacity {
        opacity,
        takes_presses,
    })
}

/// Checks the platform's paste control among the views `laid` against what a script expects of it.
///
/// # Errors
///
/// Returns how it differs.
pub fn check_paste_control(
    laid: &LaidSlots,
    expected: &ExpectedPasteControl,
) -> Result<(), String> {
    let control = topmost_paste_control(laid, expected.slots_in);
    let as_expected = control.map_or(
        expected.expected == PasteControlExpectation::NotLaid,
        |control| is_as_expected(control, &expected.expected),
    );
    if as_expected {
        return Ok(());
    }
    let laid = control.map_or_else(
        || "no paste control".to_owned(),
        |control| format!("{control:?}, {}", said_scaling(control.scaling)),
    );
    Err(format!(
        "expected the paste control {:?}, but the last frame lays {laid}",
        expected.expected
    ))
}

fn is_as_expected(control: &LaidPlatformView, expected: &PasteControlExpectation) -> bool {
    match expected {
        PasteControlExpectation::NotLaid => false,
        PasteControlExpectation::Place(place) => control.place == *place,
        PasteControlExpectation::Colours(colours) => control.paste_control() == Some(*colours),
        PasteControlExpectation::Opacity {
            opacity,
            takes_presses,
        } => (control.opacity, control.takes_presses) == (*opacity, *takes_presses),
        PasteControlExpectation::Scaling(scaling) => scalings_match(control.scaling, *scaling),
    }
}

fn topmost_paste_control(laid: &LaidSlots, slots_in: SlotsIn) -> Option<&LaidPlatformView> {
    laid.of(slots_in)
        .iter()
        .rfind(|laid| laid.paste_control().is_some())
}

/// Presses the topmost of the platform's paste controls the last frame lays, in the middle of what shows of it, which
/// comes to the app as the platform's paste command, as on the iOS host.
///
/// # Errors
///
/// Returns why there is no such control to press, or that a view of the app's over it takes the finger.
pub fn press_platform_paste_control<A: App>(
    host: &mut TestHost<A>,
    slots_in: SlotsIn,
) -> Result<EventOutcome, String> {
    if host.state().abilities.paste_control != PasteControl::Platform {
        return Err("this host lays no paste control of the platform's".to_owned());
    }
    let laid = laid_by(host)?;
    let Some(control) = topmost_paste_control(&laid, slots_in) else {
        return Err(
            "expected the last frame to hold a slot for the platform's paste control, but it holds none"
                .to_owned(),
        );
    };
    if !control.takes_presses {
        return Err(
            "the last frame's slot for the platform's paste control takes no presses, as while the toolbar fades out"
                .to_owned(),
        );
    }
    let shown = (control.place.shown())
        .ok_or("nothing of the platform's paste control shows, outside what clips it")?;
    if !host
        .app()
        .leaves_finger_to_platform_view(slots_in.in_app_area_coordinates(middle_of(shown)))
    {
        return Err(
            "a view of the app's over the platform's paste control takes the finger there"
                .to_owned(),
        );
    }
    Ok(host.send_platform_paste_control_press())
}

const fn middle_of(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

impl SlotsIn {
    /// Where `point`, from the area's own top left corner, lies in app area coordinates.
    pub const fn in_app_area_coordinates(self, point: Point) -> Point {
        match self {
            Self::AppArea => point,
            Self::Sheet => SheetArea::in_app_area_coordinates(point),
        }
    }
}
