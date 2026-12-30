use geometry::Rect;
use host_contract::{App, EventOutcome, LaidPlatformView};
use host_test::TestHost;

use crate::script::drawn_in_steps::{read_rect, written_rect};
use crate::script::slot_steps::{
    LaidSlots, PlatformViewsExpectation, SlotsIn, laid_by, read_slots_in,
};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::toolbar_steps::ToolbarStep;
use crate::script::words::Values;

/// A segmented control of the platform's as a script expects it: its label, the rectangle its slot gives it, its
/// segments' words, and the words of the chosen one.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpectedSegmentedControl {
    pub slots_in: SlotsIn,
    pub label: String,
    pub rect: Rect,
    pub segments: Vec<String>,
    pub chosen: Option<String>,
}

/// A segment a script has the person choose in a segmented control of the platform's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformSegmentChoice {
    /// The area the control lies in.
    pub slots_in: SlotsIn,
    /// The control's label.
    pub label: String,
    /// The segment's words.
    pub segment: String,
}

/// The steps about the platform's segmented controls.
pub const SEGMENTED_CONTROL_STEPS: &[(&str, ReadStep)] = &[
    ("expect platform segmented control", read_expected),
    ("platform segmented control", |values| {
        let slots_in = read_slots_in(values)?;
        let label = values.word("the control's label")?.text.clone();
        values.exactly("chooses")?;
        let segment = values.word("the segment's words")?.text.clone();
        Ok(Step::Toolbar(ToolbarStep::ChoosePlatformSegment(
            PlatformSegmentChoice {
                slots_in,
                label,
                segment,
            },
        )))
    }),
];

fn read_expected(values: &mut Values<'_>) -> Result<Step, String> {
    let slots_in = read_slots_in(values)?;
    let label = values.word("the control's label")?.text.clone();
    values.exactly("at")?;
    let rect = read_rect(values)?;
    values.exactly("showing")?;
    let mut chosen = None;
    let segments = values.list(|values| {
        let words = values.word("a segment's words")?.text.clone();
        if values.next_is("chosen") {
            values.exactly("chosen")?;
            chosen = Some(words.clone());
        }
        Ok(words)
    })?;
    Ok(Step::Expect(Expectation::PlatformViews(
        PlatformViewsExpectation::SegmentedControl(ExpectedSegmentedControl {
            slots_in,
            label,
            rect,
            segments,
            chosen,
        }),
    )))
}

/// Checks the platform's segmented control among the views `laid` that has the label a script expects.
///
/// # Errors
///
/// Returns how it differs.
pub fn check_segmented_control(
    laid: &LaidSlots,
    expected: &ExpectedSegmentedControl,
) -> Result<(), String> {
    let control = labelled(laid, expected.slots_in, &expected.label)?;
    let found = as_expected_by_a_script(control, expected.slots_in);
    if found.as_ref() == Some(expected) {
        return Ok(());
    }
    Err(format!(
        "expected the platform's segmented control {}, but the last frame lays {}",
        said(expected),
        found.as_ref().map_or_else(|| "none".to_owned(), said)
    ))
}

fn as_expected_by_a_script(
    control: &LaidPlatformView,
    slots_in: SlotsIn,
) -> Option<ExpectedSegmentedControl> {
    let content = control.segmented_control_content()?;
    let segments: Vec<String> = (content.segments.iter())
        .map(|words| (*words).to_owned())
        .collect();
    Some(ExpectedSegmentedControl {
        slots_in,
        label: content.label.to_owned(),
        rect: control.place.rect,
        chosen: content.chosen.map(|chosen| segments[chosen].clone()),
        segments,
    })
}

fn said(control: &ExpectedSegmentedControl) -> String {
    let segments: Vec<String> = (control.segments.iter())
        .map(|words| {
            if control.chosen.as_ref() == Some(words) {
                format!("\"{words}\" chosen")
            } else {
                format!("\"{words}\"")
            }
        })
        .collect();
    format!(
        "\"{}\" at {} showing {}",
        control.label,
        written_rect(control.rect),
        segments.join(", ")
    )
}

fn labelled<'laid>(
    laid: &'laid LaidSlots,
    slots_in: SlotsIn,
    label: &str,
) -> Result<&'laid LaidPlatformView, String> {
    let is_labelled = |laid: &&LaidPlatformView| {
        (laid.segmented_control_content()).is_some_and(|content| content.label == label)
    };
    (laid.of(slots_in).views.iter())
        .find(is_labelled)
        .ok_or_else(|| {
            format!(
                "the last frame lays no segmented control of the platform's labelled \"{label}\""
            )
        })
}

/// Chooses a segment in one of the platform's segmented controls the last frame lays, which comes to the app by the key
/// of the control's slot.
///
/// # Errors
///
/// Returns why the person cannot choose it.
pub fn choose_platform_segment<A: App>(
    host: &mut TestHost<A>,
    choice: &PlatformSegmentChoice,
) -> Result<EventOutcome, String> {
    let laid = laid_by(host)?;
    let control = labelled(&laid, choice.slots_in, &choice.label)?;
    let shown = (control.place.shown())
        .filter(|_| control.takes_presses)
        .ok_or("the platform's segmented control takes no presses, or nothing of it shows")?;
    if !host
        .app()
        .leaves_finger_to_platform_view(choice.slots_in.in_app_area_coordinates(shown.middle()))
    {
        return Err(
            "a view of the app's over the platform's segmented control takes the finger there"
                .to_owned(),
        );
    }
    let segment = (control.segmented_control_content())
        .and_then(|content| (content.segments.iter()).position(|words| *words == choice.segment))
        .ok_or_else(|| {
            format!(
                "the platform's segmented control \"{}\" has no segment \"{}\"",
                choice.label, choice.segment
            )
        })?;
    Ok(host.choose_platform_segment(control.key, segment))
}
