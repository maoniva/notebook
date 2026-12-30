use geometry::{Insets, Point, Rect, Scaling, Size};
use host_contract::{AppArea, InputOffset, InputSelection};

use crate::script::segmented_control_steps::PlatformSegmentChoice;
use crate::script::slot_steps::SlotsIn;
use crate::script::steps::{ReadStep, Step};
use crate::script::window_steps::app_area_size;
use crate::script::words::Values;

/// A step about the toolbar and the parts of the app area it keeps clear of.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolbarStep {
    Covered(Insets),
    Keyboard(Option<f32>),
    PlatformSelects(InputSelection),
    PlatformSendsSelectAll,
    PlatformAsksForEditMenu { after_tap_in_place: bool },
    PlatformDragsSelection { started: bool },
    KeyboardFloatsCaret { started: bool },
    PlatformEndsTextInput,
    ExpectToolbar(Option<Rect>),
    ExpectToolbarOpacity(u8),
    ExpectToolbarScaling(Scaling),
    ExpectChosenHeading(Option<Rect>),
    ExpectControls(Vec<ExpectedControl>),
    ExpectEditMenusShown(usize),
    PressPlatformPasteControl(SlotsIn),
    ChoosePlatformSegment(PlatformSegmentChoice),
}

impl ToolbarStep {
    /// The app area after the step when it is `area` now, for a step that changes what covers it. A keyboard lies along
    /// the bottom of the area, as wide as it.
    pub fn app_area_after(&self, area: AppArea) -> Option<AppArea> {
        match *self {
            Self::Covered(covered) => Some(AppArea { covered, ..area }),
            Self::Keyboard(height) => Some(AppArea {
                keyboard: height.map(|height| keyboard_place(area.size, height)),
                ..area
            }),
            _ => None,
        }
    }
}

fn keyboard_place(app_area_size: Size, height: f32) -> Rect {
    Rect::new(
        Point::new(0.0, app_area_size.height - height),
        Size::new(app_area_size.width, height),
    )
}

/// A toolbar control as a script expects it: the name of its action, and whether it is on and enabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedControl {
    pub action_name: String,
    pub on: bool,
    pub enabled: bool,
}

pub const TOOLBAR_STEPS: &[(&str, ReadStep)] = &[
    ("covered insets", |values| {
        let mut inset = || values.number("a distance in pixels");
        let (top, right, bottom, left) = (inset()?, inset()?, inset()?, inset()?);
        Ok(Step::Toolbar(ToolbarStep::Covered(Insets::new(
            top, right, bottom, left,
        ))))
    }),
    ("keyboard shows", |values| {
        let height = values.number("a height in pixels")?;
        values.exactly("pixels")?;
        values.exactly("tall")?;
        Ok(Step::Toolbar(ToolbarStep::Keyboard(Some(height))))
    }),
    ("keyboard hides", |_| {
        Ok(Step::Toolbar(ToolbarStep::Keyboard(None)))
    }),
    ("platform selects", |values| {
        let anchor = InputOffset(values.number("an offset in bytes of the input text")?);
        values.exactly("to")?;
        let head = InputOffset(values.number("an offset in bytes of the input text")?);
        Ok(Step::Toolbar(ToolbarStep::PlatformSelects(
            InputSelection { anchor, head },
        )))
    }),
    ("platform sends select all", |_| {
        Ok(Step::Toolbar(ToolbarStep::PlatformSendsSelectAll))
    }),
    ("platform asks for edit menu", |values| {
        let after_tap_in_place = values.next_is("after");
        if after_tap_in_place {
            for word in ["after", "a", "tap", "in", "place"] {
                values.exactly(word)?;
            }
        }
        Ok(Step::Toolbar(ToolbarStep::PlatformAsksForEditMenu {
            after_tap_in_place,
        }))
    }),
    ("platform starts dragging the selection", |_| {
        Ok(Step::Toolbar(ToolbarStep::PlatformDragsSelection {
            started: true,
        }))
    }),
    ("platform stops dragging the selection", |_| {
        Ok(Step::Toolbar(ToolbarStep::PlatformDragsSelection {
            started: false,
        }))
    }),
    ("keyboard starts floating the caret", |_| {
        Ok(Step::Toolbar(ToolbarStep::KeyboardFloatsCaret {
            started: true,
        }))
    }),
    ("keyboard stops floating the caret", |_| {
        Ok(Step::Toolbar(ToolbarStep::KeyboardFloatsCaret {
            started: false,
        }))
    }),
    ("platform ends text input", |_| {
        Ok(Step::Toolbar(ToolbarStep::PlatformEndsTextInput))
    }),
    ("expect toolbar at", |values| {
        let x = values.number("an x in pixels")?;
        let y = values.number("a y in pixels")?;
        let size: Size = app_area_size(values)?;
        Ok(Step::Toolbar(ToolbarStep::ExpectToolbar(Some(Rect::new(
            Point::new(x, y),
            size,
        )))))
    }),
    ("expect no toolbar", |_| {
        Ok(Step::Toolbar(ToolbarStep::ExpectToolbar(None)))
    }),
    ("expect toolbar opacity", |values| {
        let opacity = values.number("an opacity from 0 to 255")?;
        Ok(Step::Toolbar(ToolbarStep::ExpectToolbarOpacity(opacity)))
    }),
    ("expect toolbar scale", |values| {
        Ok(Step::Toolbar(ToolbarStep::ExpectToolbarScaling(
            read_scaling(values)?,
        )))
    }),
    ("expect chosen heading at", |values| {
        let x = values.number("an x in pixels")?;
        let y = values.number("a y in pixels")?;
        let size: Size = app_area_size(values)?;
        Ok(Step::Toolbar(ToolbarStep::ExpectChosenHeading(Some(
            Rect::new(Point::new(x, y), size),
        ))))
    }),
    ("expect no chosen heading", |_| {
        Ok(Step::Toolbar(ToolbarStep::ExpectChosenHeading(None)))
    }),
    ("expect toolbar controls", read_expect_controls),
    ("expect edit menus shown", |values| {
        let count = values.number("a count")?;
        Ok(Step::Toolbar(ToolbarStep::ExpectEditMenusShown(count)))
    }),
];

/// Reads a scaling: its factor and the point it is about.
pub fn read_scaling(values: &mut Values) -> Result<Scaling, String> {
    let factor = values.number("a scale, 1 for the whole size")?;
    values.exactly("about")?;
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    Ok(Scaling::new(Point::new(x, y), factor))
}

fn read_expect_controls(values: &mut Values) -> Result<Step, String> {
    let mut controls = Vec::new();
    for control_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut words: Vec<&str> = control_words
            .iter()
            .map(|word| word.text.as_str())
            .collect();
        let state = words.last().copied();
        let on = state == Some("on");
        let enabled = state != Some("disabled");
        if on || !enabled {
            words.pop();
        }
        if words.is_empty() {
            return Err("expected the name of a control's action".to_owned());
        }
        controls.push(ExpectedControl {
            action_name: words.join(" "),
            on,
            enabled,
        });
    }
    Ok(Step::Toolbar(ToolbarStep::ExpectControls(controls)))
}

/// Whether two scalings are one to four decimal places of their factors, and about one point unless they leave
/// everything as it is.
pub fn scalings_match(drawn: Scaling, expected: Scaling) -> bool {
    (drawn.factor - expected.factor).abs() <= SCALE_WRITTEN_TO_FOUR_PLACES
        && (drawn.about == expected.about || (drawn.is_none() && expected.is_none()))
}

/// A scaling in the words of a step.
pub fn said_scaling(scaling: Scaling) -> String {
    format!(
        "a scale of {:.4} about {} {}",
        scaling.factor, scaling.about.x, scaling.about.y
    )
}

const SCALE_WRITTEN_TO_FOUR_PLACES: f32 = 0.000_05;
