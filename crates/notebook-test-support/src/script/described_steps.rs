use std::fmt;

use geometry::{Point, Rect, Size};
use interface_kit::{ControlState, Role, ValueSteps};

use crate::script::pointer_place::PointerStep;
use crate::script::sheet_steps::rect_in_its_area;
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A control as a script names it: its role, which of several of that role and label it is, its label, and the
/// control it is inside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlName {
    pub role: Role,
    pub number: Option<usize>,
    pub label: Option<String>,
    pub inside: Option<Box<Self>>,
}

impl fmt::Display for ControlName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(role_word(self.role))?;
        if let Some(number) = self.number {
            write!(f, " {number}")?;
        }
        if let Some(label) = &self.label {
            write!(f, " \"{label}\"")?;
        }
        if let Some(inside) = &self.inside {
            write!(f, " in {inside}")?;
        }
        Ok(())
    }
}

/// A control directly inside another, with its states, as `expect <control> holds` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldControl {
    pub role: Role,
    pub label: String,
    pub states: Vec<ControlState>,
}

/// A step that names a control by its role and label: input at its middle, or an expectation of how the app
/// describes it.
#[derive(Clone, Debug, PartialEq)]
pub enum DescribedStep {
    Mouse(PointerStep, ControlName),
    Tap(ControlName),
    FingerDown(ControlName),
    Expect(DescribedExpectation),
    ExpectFocusDrawn(ControlName),
    ExpectFocusNotDrawn(ControlName),
    ExpectFieldSelection { anchor: usize, head: usize },
}

/// An expectation of how the app describes a control.
#[derive(Clone, Debug, PartialEq)]
pub enum DescribedExpectation {
    At(ControlName, Rect),
    None(ControlName),
    States(ControlName, Vec<ControlState>),
    Holds(ControlName, Vec<HeldControl>),
    Reads(ControlName, Option<String>),
    Counts(ControlName, usize),
    Steps(ControlName, ValueSteps),
    Problem(ControlName, Option<String>),
    FocusOn(ControlName),
}

/// The word for each role in a script.
pub const ROLE_WORDS: &[(&str, Role)] = &[
    ("button", Role::Button),
    ("menu button", Role::MenuButton),
    ("segment", Role::Segment),
    ("group", Role::Group),
    ("list", Role::List),
    ("list row", Role::ListRow),
    ("menu", Role::Menu),
    ("menu item", Role::MenuItem),
    ("text field", Role::TextField),
    ("slider", Role::Slider),
    ("dialog", Role::Dialog),
    ("calendar", Role::Calendar),
    ("day", Role::Day),
    ("heading", Role::Heading),
    ("text", Role::Text),
    ("text area", Role::TextArea),
];

/// The word for each state in a script, in the order an expectation names them.
pub const STATE_WORDS: &[(&str, ControlState)] = &[
    ("disabled", ControlState::Disabled),
    ("on", ControlState::On),
    ("marked", ControlState::Marked),
    ("focused", ControlState::Focused),
    ("expanded", ControlState::Expanded),
    ("destructive", ControlState::Destructive),
    ("modal", ControlState::Modal),
];

const ROLES: &str = "the role of a control, such as button, segment, group or text area";

/// The steps that name a control by its role and label, read beside the others. A step that begins with
/// `move pointer to` or `expect` and names no control is another table's.
pub const DESCRIBED_STEPS: &[(&str, ReadStep)] = &[
    ("click", |values| mouse(values, PointerStep::Click)),
    ("press", |values| mouse(values, PointerStep::Press)),
    ("release on", |values| mouse(values, PointerStep::Release)),
    ("right click", |values| {
        mouse(values, PointerStep::RightClick)
    }),
    ("tap", |values| {
        Ok(Step::Described(DescribedStep::Tap(control_name(values)?)))
    }),
    ("finger down on", |values| {
        Ok(Step::Described(DescribedStep::FingerDown(control_name(
            values,
        )?)))
    }),
    ("expect", read_expect),
    ("expect focus on", |values| {
        let name = control_name(values)?;
        if values.next_is("drawn") {
            values.exactly("drawn")?;
            return Ok(Step::Described(DescribedStep::ExpectFocusDrawn(name)));
        }
        if values.next_is("not") {
            values.exactly("not")?;
            values.exactly("drawn")?;
            return Ok(Step::Described(DescribedStep::ExpectFocusNotDrawn(name)));
        }
        Ok(Step::Described(DescribedStep::Expect(
            DescribedExpectation::FocusOn(name),
        )))
    }),
    ("expect field selection", |values| {
        let anchor = values.number("the anchor, in bytes")?;
        values.exactly("to")?;
        let head = values.number("the head, in bytes")?;
        Ok(Step::Described(DescribedStep::ExpectFieldSelection {
            anchor,
            head,
        }))
    }),
    ("expect no", |values| {
        Ok(Step::Described(DescribedStep::Expect(
            DescribedExpectation::None(control_name(values)?),
        )))
    }),
];

/// Reads `move pointer to` followed by a control, where the step names no point.
pub fn read_move_pointer_to_control(values: &mut Values) -> Result<Step, String> {
    mouse(values, PointerStep::Move)
}

fn mouse(values: &mut Values, step: PointerStep) -> Result<Step, String> {
    Ok(Step::Described(DescribedStep::Mouse(
        step,
        control_name(values)?,
    )))
}

fn read_expect(values: &mut Values) -> Result<Step, String> {
    let name = control_name(values)?;
    let what = values.one_of(
        "at, is, holds, reads, counts, has or steps",
        &[
            ("at", 0),
            ("is", 1),
            ("holds", 2),
            ("reads", 3),
            ("counts", 4),
            ("has", 5),
            ("steps", 6),
        ],
    )?;
    let expectation = match what {
        0 => DescribedExpectation::At(name, rect(values)?),
        1 => DescribedExpectation::States(name, states(values)?),
        2 => DescribedExpectation::Holds(name, held_controls(values)?),
        3 => DescribedExpectation::Reads(name, value(values)?),
        5 => DescribedExpectation::Problem(name, problem(values)?),
        6 => DescribedExpectation::Steps(name, value_steps(values)?),
        _ => {
            let count = values.number("a number of rows")?;
            values.exactly("rows")?;
            DescribedExpectation::Counts(name, count)
        }
    };
    Ok(Step::Described(DescribedStep::Expect(expectation)))
}

fn value_steps(values: &mut Values) -> Result<ValueSteps, String> {
    let up = values.next_is("up");
    values.one_of("up, down, or up and down", &[("up", ()), ("down", ())])?;
    if up && values.next_is("and") {
        values.exactly("and")?;
        values.exactly("down")?;
        return Ok(ValueSteps { up, down: true });
    }
    Ok(ValueSteps { up, down: !up })
}

fn problem(values: &mut Values) -> Result<Option<String>, String> {
    if values.next_is("no") {
        values.exactly("no")?;
        values.exactly("problem")?;
        return Ok(None);
    }
    values.exactly("problem")?;
    match values.peek() {
        Some(word) if word.quoted => Ok(Some(values.word("a problem")?.text.clone())),
        _ => Err(missing("a problem in quotes, or no problem", values)),
    }
}

fn value(values: &mut Values) -> Result<Option<String>, String> {
    if values.next_is("nothing") {
        values.exactly("nothing")?;
        return Ok(None);
    }
    match values.peek() {
        Some(word) if word.quoted => Ok(Some(values.word("a value")?.text.clone())),
        _ => Err(missing("a value in quotes, or nothing", values)),
    }
}

fn control_name(values: &mut Values) -> Result<ControlName, String> {
    let role = values.one_of(ROLES, ROLE_WORDS)?;
    let number = values
        .peek()
        .filter(|word| !word.quoted)
        .and_then(|word| word.text.parse().ok());
    if number.is_some() {
        values.word("a number")?;
    }
    let label = match values.peek() {
        Some(word) if word.quoted => Some(values.word("a label")?.text.clone()),
        _ if number.is_some() => None,
        _ => return Err(missing("a label in quotes", values)),
    };
    let inside = if values.next_is("in") {
        values.exactly("in")?;
        Some(Box::new(control_name(values)?))
    } else {
        None
    };
    Ok(ControlName {
        role,
        number,
        label,
        inside,
    })
}

fn missing(what: &str, values: &Values) -> String {
    values.peek().map_or_else(
        || format!("expected {what}, but the line ends"),
        |word| format!("expected {what}, but found \"{}\"", word.text),
    )
}

fn rect(values: &mut Values) -> Result<Rect, String> {
    let x = values.number("an x in pixels")?;
    let y = values.number("a y in pixels")?;
    values.exactly(",")?;
    let width = values.number("a width in pixels")?;
    values.exactly("by")?;
    let height = values.number("a height in pixels")?;
    rect_in_its_area(
        Rect::new(Point::new(x, y), Size::new(width, height)),
        values,
    )
}

fn states(values: &mut Values) -> Result<Vec<ControlState>, String> {
    if values.next_is("plain") {
        values.exactly("plain")?;
        return Ok(Vec::new());
    }
    let mut states = vec![values.one_of("a state, or plain", STATE_WORDS)?];
    while values.next_is(",") {
        values.exactly(",")?;
        states.push(values.one_of("a state", STATE_WORDS)?);
    }
    Ok(states)
}

fn held_controls(values: &mut Values) -> Result<Vec<HeldControl>, String> {
    if values.next_is("nothing") {
        values.exactly("nothing")?;
        return Ok(Vec::new());
    }
    let mut held = Vec::new();
    loop {
        let role = values.one_of(ROLES, ROLE_WORDS)?;
        let label = match values.peek() {
            Some(word) if word.quoted => values.word("a label")?.text.clone(),
            _ => return Err(missing("a label in quotes", values)),
        };
        let mut states = Vec::new();
        while !values.rest_is_empty() && !values.next_is(",") {
            states.push(values.one_of("a state", STATE_WORDS)?);
        }
        held.push(HeldControl {
            role,
            label,
            states,
        });
        if values.rest_is_empty() {
            return Ok(held);
        }
        values.exactly(",")?;
    }
}

/// The word a script uses for `role`.
pub fn role_word(role: Role) -> &'static str {
    ROLE_WORDS
        .iter()
        .find(|(_, word_role)| *word_role == role)
        .map_or("control", |(word, _)| word)
}

/// The word a script uses for `state`.
pub fn state_word(state: ControlState) -> &'static str {
    STATE_WORDS
        .iter()
        .find(|(_, word_state)| *word_state == state)
        .map_or("state", |(word, _)| word)
}
