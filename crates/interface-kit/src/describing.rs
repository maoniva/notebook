use geometry::{Point, Rect, Size, pixels_from_f64};
use host_contract::ScrollAxis;

use crate::kit_scroller::axis::AlongAxis;

/// One control, or one part of one, as a person would name it.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlDescription {
    /// Which control it is, the same while the control lives.
    pub id: ControlId,
    /// The control it is a part of, or `None` for one that is a part of nothing.
    pub parent: Option<ControlId>,
    /// What it is.
    pub role: Role,
    /// What a person would call it: the words on it where it shows words, and what it does where it shows a
    /// picture. Never empty in [`ControlDescriptions`].
    pub label: String,
    /// What it holds beside its label: a text field's text, a list row's second line, a menu item's second line.
    pub value: Option<String>,
    /// Where it was last placed, in the app area, clipped to what shows of it: no wider or taller than nothing where
    /// none of it shows.
    pub rect: Rect,
    /// The states it is in.
    pub states: ControlStates,
    /// For a list row: its number from 1 and how many rows the list has.
    pub place_in_set: Option<PlaceInSet>,
    /// For a slider: which way its value can go a step.
    pub steps: Option<ValueSteps>,
    /// For a text field: what is wrong with what is typed.
    pub problem: Option<String>,
}

/// Which control a description is of. `control` is chosen by the control's user, as a scroller's name is; `part` is
/// 0 for the control itself and a key its user gives for a part, such as a list row's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ControlId {
    /// The name of the control.
    pub control: &'static str,
    /// 0 for the control itself, and the key of one of its parts otherwise.
    pub part: u64,
}

impl ControlId {
    /// The id of `part` of the control named `control`, or of the control itself with a part of 0.
    #[must_use]
    pub const fn new(control: &'static str, part: u64) -> Self {
        Self { control, part }
    }
}

/// Which of how many a list row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceInSet {
    /// Its number, from 1.
    pub number: usize,
    /// How many there are, built or not.
    pub count: usize,
}

/// Which way a control's value can go a step, as the arrow keys take it while the control has the keyboard's focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueSteps {
    /// Whether it can go up.
    pub up: bool,
    /// Whether it can go down.
    pub down: bool,
}

/// What a control is, as a person or a screen reader would take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// A button that does one thing.
    Button,
    /// A button that opens a menu.
    MenuButton,
    /// One segment of a segmented control.
    Segment,
    /// Controls that belong together: a row, a segmented control, a sidebar.
    Group,
    /// A list.
    List,
    /// One row of a list.
    ListRow,
    /// An open menu or submenu.
    Menu,
    /// One item of a menu.
    MenuItem,
    /// A text field.
    TextField,
    /// An amount a person drags or steps between two ends.
    Slider,
    /// A dialog.
    Dialog,
    /// A calendar's month.
    Calendar,
    /// One day of a calendar.
    Day,
    /// Words a person reads and cannot press.
    Text,
    /// Text of many lines that a person edits, such as the notebook view.
    TextArea,
}

/// One state a control can be in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlState {
    /// It cannot be used now.
    Disabled,
    /// It is shown on: a format the selection has, a chosen segment, a check mark, today in a calendar.
    On,
    /// It is the one marked among its neighbours: the list row being read, the chosen day.
    Marked,
    /// It has the keyboard's focus, or the keys are on it.
    Focused,
    /// What it opens is open: a menu button's menu, a menu item's submenu.
    Expanded,
    /// Using it deletes or loses something.
    Destructive,
    /// Nothing outside it can be used while it shows.
    Modal,
}

/// Every [`ControlState`], in the order a description names them.
pub const CONTROL_STATES: [ControlState; 7] = [
    ControlState::Disabled,
    ControlState::On,
    ControlState::Marked,
    ControlState::Focused,
    ControlState::Expanded,
    ControlState::Destructive,
    ControlState::Modal,
];

/// The states a control is in, as a set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ControlStates {
    held_states: u8,
}

impl ControlStates {
    /// No state at all.
    pub const NONE: Self = Self { held_states: 0 };

    /// These states and `state` too.
    #[must_use]
    pub const fn with(self, state: ControlState) -> Self {
        Self {
            held_states: self.held_states | state_bit(state),
        }
    }

    /// These states, and `state` too when `held` is true.
    #[must_use]
    pub const fn with_if(self, state: ControlState, held: bool) -> Self {
        if held { self.with(state) } else { self }
    }

    /// These states and every one of `other` too.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            held_states: self.held_states | other.held_states,
        }
    }

    /// Whether `state` is among these.
    #[must_use]
    pub const fn contains(self, state: ControlState) -> bool {
        self.held_states & state_bit(state) != 0
    }
}

const fn state_bit(state: ControlState) -> u8 {
    match state {
        ControlState::Disabled => 1,
        ControlState::On => 2,
        ControlState::Marked => 4,
        ControlState::Focused => 8,
        ControlState::Expanded => 16,
        ControlState::Destructive => 32,
        ControlState::Modal => 64,
    }
}

/// The controls of one frame: every parent before its parts, and controls beside each other in reading order. It
/// refuses a description whose label is empty, and keeps the id of each it refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlDescriptions {
    descriptions: Vec<ControlDescription>,
    rects_at_any_offset: Vec<Rect>,
    unlabelled: Vec<ControlId>,
}

impl ControlDescriptions {
    /// Whether a description of `control` is among them.
    #[must_use]
    pub fn describes(&self, control: ControlId) -> bool {
        self.descriptions
            .iter()
            .any(|description| description.id == control)
    }

    /// Adds `description` after the others, or, when its label is empty, keeps only its id among the refused.
    pub fn push(&mut self, description: ControlDescription) {
        if description.label.is_empty() {
            self.unlabelled.push(description.id);
        } else {
            self.rects_at_any_offset.push(description.rect);
            self.descriptions.push(description);
        }
    }

    pub(crate) fn append_from_leaf(
        &mut self,
        own: Self,
        place: Point,
        parent: Option<ControlId>,
        focused: Option<ControlId>,
    ) {
        for description in own.descriptions {
            let states = description
                .states
                .with_if(ControlState::Focused, Some(description.id) == focused);
            self.push(ControlDescription {
                rect: moved_to_place(description.rect, place),
                parent: description.parent.or(parent),
                states,
                ..description
            });
        }
        self.unlabelled.extend(own.unlabelled);
    }

    /// Changes each description kept, in place, such as to mark the one with the keyboard's focus.
    pub fn edit(&mut self, mut change: impl FnMut(&mut ControlDescription)) {
        for (description, at_any_offset) in
            (self.descriptions.iter_mut()).zip(&mut self.rects_at_any_offset)
        {
            let before = description.rect;
            change(description);
            if description.rect != before {
                *at_any_offset = description.rect;
            }
        }
    }

    pub(crate) fn clip_to(&mut self, region: Rect, scrolled: Option<ScrolledRange>) {
        for (description, at_any_offset) in
            (self.descriptions.iter_mut()).zip(&mut self.rects_at_any_offset)
        {
            description.rect = clipped_to(description.rect, region);
            if let Some(range) = scrolled.filter(|_| has_area(*at_any_offset)) {
                *at_any_offset = range.swept_by(*at_any_offset);
            }
            *at_any_offset = clipped_to(*at_any_offset, region);
        }
    }

    pub(crate) fn shown_at_some_offset(&self) -> impl Iterator<Item = &ControlDescription> {
        (self.descriptions.iter())
            .zip(&self.rects_at_any_offset)
            .filter(|(description, at_any_offset)| {
                has_area(description.rect) || has_area(**at_any_offset)
            })
            .map(|(description, _)| description)
    }

    /// Adds `other`'s descriptions after these, with the ids of the controls it refused.
    pub fn append(&mut self, other: Self) {
        self.descriptions.extend(other.descriptions);
        (self.rects_at_any_offset).extend(other.rects_at_any_offset);
        self.unlabelled.extend(other.unlabelled);
    }

    /// The descriptions, in the order they were added.
    #[must_use]
    pub fn as_slice(&self) -> &[ControlDescription] {
        &self.descriptions
    }

    /// The ids of the controls refused for having no label, in the order they were added.
    #[must_use]
    pub fn unlabelled(&self) -> &[ControlId] {
        &self.unlabelled
    }
}

/// Which controls are described, and which of them are disabled, worked out without the rest of their descriptions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DescribedControls {
    controls: Vec<(ControlId, bool)>,
}

impl DescribedControls {
    /// Adds `control` after the others, disabled or not.
    pub fn push(&mut self, control: ControlId, disabled: bool) {
        self.controls.push((control, disabled));
    }

    /// Whether `control` is among them.
    #[must_use]
    pub fn describes(&self, control: ControlId) -> bool {
        self.ids().any(|id| id == control)
    }

    /// Whether `control` is among them and not disabled.
    #[must_use]
    pub fn describes_enabled(&self, control: ControlId) -> bool {
        self.controls.contains(&(control, false))
    }

    /// Their ids, in the order they were added.
    pub fn ids(&self) -> impl Iterator<Item = ControlId> {
        self.controls.iter().map(|(id, _)| *id)
    }

    pub(crate) fn of(descriptions: &ControlDescriptions) -> Self {
        let mut controls = Self::default();
        controls.push_all_of(descriptions);
        controls
    }

    pub(crate) fn push_all_of(&mut self, descriptions: &ControlDescriptions) {
        for description in descriptions.as_slice() {
            self.push(
                description.id,
                description.states.contains(ControlState::Disabled),
            );
        }
    }
}

/// Something that shows controls and can say what they are.
pub trait DescribesControls {
    /// Its controls as they were last placed, in the order they are drawn, worked out when asked.
    fn control_descriptions(&self) -> ControlDescriptions;
}

/// `point`, given in the app area, in the coordinates of a view drawn at `place`: the inverse of
/// [`moved_to_place`].
pub const fn moved_from_place(point: Point, place: Point) -> Point {
    Point::new(point.x - place.x, point.y - place.y)
}

pub fn moved_to_place(rect: Rect, place: Point) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + place.x, rect.origin.y + place.y),
        rect.size,
    )
}

/// `rect` cut to `region`: no wider or taller than nothing where none of it lies there.
pub fn clipped_to(rect: Rect, region: Rect) -> Rect {
    let left = region.origin.x;
    let right = left + region.size.width;
    let top = region.origin.y;
    let bottom = top + region.size.height;
    let start = Point::new(
        rect.origin.x.clamp(left, right),
        rect.origin.y.clamp(top, bottom),
    );
    let end = Point::new(
        (rect.origin.x + rect.size.width).clamp(left, right),
        (rect.origin.y + rect.size.height).clamp(top, bottom),
    );
    Rect::new(start, Size::new(end.x - start.x, end.y - start.y))
}

fn has_area(rect: Rect) -> bool {
    rect.size.width > 0.0 && rect.size.height > 0.0
}

/// How far a scroll view's content is scrolled, of how far it can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrolledRange {
    pub axis: ScrollAxis,
    pub offset: f64,
    pub farthest_offset: f64,
}

impl ScrolledRange {
    fn swept_by(self, rect: Rect) -> Rect {
        let to_farthest = pixels_from_f64(self.offset - self.farthest_offset);
        let swept = self.axis.move_along(pixels_from_f64(self.farthest_offset));
        Rect::new(
            rect.origin.moved_by(self.axis.move_along(to_farthest)),
            Size::new(rect.size.width + swept.x, rect.size.height + swept.y),
        )
    }
}
