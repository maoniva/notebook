use geometry::Rect;
use host_contract::{App, EventOutcome, LaidPlatformView};
use host_test::TestHost;

use crate::script::drawn_in_steps::{read_rect, written_rect};
use crate::script::slot_steps::{
    LaidSlots, PlatformViewsExpectation, SlotsIn, check_finger_reaches, laid_by, read_slots_in,
};
use crate::script::steps::{Expectation, Step};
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

/// Reads the segment a script has the person choose in a segmented control of the platform's.
pub fn read_segment_choice(values: &mut Values<'_>) -> Result<Step, String> {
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
}

/// Reads what a script expects of a segmented control of the platform's.
pub fn read_expected_segmented_control(values: &mut Values<'_>) -> Result<Step, String> {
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
    let control = control_labelled(laid, expected.slots_in, &expected.label)?;
    let found = as_expected_by_a_script(control, expected)?;
    if found == *expected {
        return Ok(());
    }
    Err(format!(
        "expected the platform's segmented control {}, but the last frame lays {}",
        written_segmented_control(expected),
        written_segmented_control(&found)
    ))
}

fn as_expected_by_a_script(
    control: &LaidPlatformView,
    expected: &ExpectedSegmentedControl,
) -> Result<ExpectedSegmentedControl, String> {
    let content = (control.segmented_control_content())
        .ok_or("the platform's view is no segmented control")?;
    let segments: Vec<String> = (content.segments.iter())
        .map(|words| (*words).to_owned())
        .collect();
    let chosen = (content.chosen)
        .map(|chosen| {
            (segments.get(chosen).cloned()).ok_or_else(|| {
                format!(
                    "the last frame says that segment {chosen}, counted from 0, is chosen in the platform's segmented \
                     control \"{}\", which has {}",
                    content.label,
                    segments.len()
                )
            })
        })
        .transpose()?;
    Ok(ExpectedSegmentedControl {
        slots_in: expected.slots_in,
        label: content.label.to_owned(),
        rect: control.place.rect,
        segments,
        chosen,
    })
}

fn written_segmented_control(control: &ExpectedSegmentedControl) -> String {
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

fn control_labelled<'laid>(
    laid: &'laid LaidSlots,
    slots_in: SlotsIn,
    label: &str,
) -> Result<&'laid LaidPlatformView, String> {
    let labelled: Vec<&LaidPlatformView> = (laid.of(slots_in).slots.iter())
        .map(|slot| &slot.laid)
        .filter(|laid| {
            (laid.segmented_control_content()).is_some_and(|content| content.label == label)
        })
        .collect();
    match labelled.as_slice() {
        [control] => Ok(control),
        others => Err(format!(
            "expected one segmented control of the platform's labelled \"{label}\", but the last frame lays {}",
            others.len()
        )),
    }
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
    let control = control_labelled(&laid, choice.slots_in, &choice.label)?;
    check_finger_reaches(host.app(), control, choice.slots_in)?;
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
