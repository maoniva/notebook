use geometry::Rect;

use super::{Calendar, CalendarDay, CalendarPart};
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

const PREVIOUS_MONTH_PART: u64 = 1;
const NEXT_MONTH_PART: u64 = 2;
const FIRST_DAY_PART: u64 = 100;

/// Where a calendar is described: inside which control, and over which rectangle.
#[derive(Clone, Copy, Debug)]
pub struct CalendarPlace {
    /// The control it is described inside.
    pub parent: Option<ControlId>,
    /// The rectangle it covers.
    pub rect: Rect,
}

impl Calendar {
    /// The id it is described with.
    #[must_use]
    pub const fn id(&self) -> ControlId {
        self.content.id
    }

    /// Adds itself at `place` as a [`Role::Calendar`], labelled by what the day is for, with the
    /// month it shows as its value and `Focused` when `focused`; then its buttons for the month before and after, and
    /// its days as [`Role::Day`]s, each labelled in full, the chosen one `Marked`, and `Focused` too when `focused`,
    /// and today `On`.
    pub fn describe(
        &self,
        place: CalendarPlace,
        focused: bool,
        descriptions: &mut ControlDescriptions,
    ) {
        let id = self.content.id;
        descriptions.push(ControlDescription {
            id,
            parent: place.parent,
            role: Role::Calendar,
            label: self.content.label.clone(),
            value: Some(self.month_words()),
            rect: place.rect,
            states: ControlStates::NONE.with_if(ControlState::Focused, focused),
            place_in_set: None,
            steps: None,
            problem: None,
        });
        for (part, number, label) in [
            (
                CalendarPart::PreviousMonth,
                PREVIOUS_MONTH_PART,
                "Previous Month",
            ),
            (CalendarPart::NextMonth, NEXT_MONTH_PART, "Next Month"),
        ] {
            descriptions.push(ControlDescription {
                id: ControlId::new(id.control, number),
                parent: Some(id),
                role: Role::Button,
                label: label.to_owned(),
                value: None,
                rect: self.button_rect(part),
                states: ControlStates::NONE,
                place_in_set: None,
                steps: None,
                problem: None,
            });
        }
        for day in 1..=self.shown_month.days_in_its_month() {
            let this_day = CalendarDay {
                day,
                ..self.shown_month
            };
            let chosen = this_day == self.content.chosen;
            descriptions.push(ControlDescription {
                id: ControlId::new(id.control, FIRST_DAY_PART + u64::from(day)),
                parent: Some(id),
                role: Role::Day,
                label: self.day_words(this_day),
                value: None,
                rect: self.day_rect(day),
                states: ControlStates::NONE
                    .with_if(ControlState::On, this_day == self.content.today)
                    .with_if(ControlState::Marked, chosen)
                    .with_if(ControlState::Focused, chosen && focused),
                place_in_set: None,
                steps: None,
                problem: None,
            });
        }
    }
}
