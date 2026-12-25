use geometry::{Point, Rect, Size, pixels_from_whole_u32};
use text_layout::ParagraphLayout;

use super::{Dialog, DialogButtonKind, DialogPart};
use crate::calendar::CalendarPlace;
use crate::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

const MESSAGE_PART: u64 = 1;

/// The part id of a dialog's text field.
pub const FIELD_PART: u64 = 2;

const FIRST_BUTTON_PART: u64 = 16;

impl Dialog {
    /// Adds itself, inside no control, as a modal dialog labelled with its title, holding its message as text, its
    /// field with its problem, and its buttons. It adds nothing while it goes.
    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let Some(placed) = self.placed.as_ref().filter(|_| self.is_open()) else {
            return;
        };
        descriptions.push(ControlDescription {
            id: self.id,
            parent: None,
            role: Role::Dialog,
            label: self.title.clone(),
            value: None,
            rect: placed.panel,
            states: ControlStates::NONE.with(ControlState::Modal),
            place_in_set: None,
            steps: None,
            problem: None,
        });
        if let Some((message_layout, at)) = placed.message.as_ref() {
            descriptions.push(self.message_description(message_layout, *at));
        }
        if let Some(field) = self.field.as_ref() {
            field.describe(Some(self.id), self.problem.as_deref(), descriptions);
        }
        if let Some(calendar) = self.calendar.as_ref() {
            calendar.describe(
                CalendarPlace {
                    parent: Some(self.id),
                    rect: calendar.rect(),
                },
                self.focused == DialogPart::Calendar,
                descriptions,
            );
        }
        for (index, placed_button) in self.placed_buttons.iter().enumerate() {
            let states = ControlStates::NONE
                .with_if(ControlState::Disabled, !self.button_enabled(index))
                .with_if(
                    ControlState::Focused,
                    self.focused == DialogPart::Button(index),
                )
                .with_if(
                    ControlState::Destructive,
                    placed_button.button.kind == DialogButtonKind::Destructive,
                );
            descriptions.push(ControlDescription {
                id: ControlId::new(
                    self.id.control,
                    FIRST_BUTTON_PART + u64::try_from(index).unwrap_or(u64::MAX),
                ),
                parent: Some(self.id),
                role: Role::Button,
                label: placed_button.button.label.clone(),
                value: None,
                rect: placed_button.rect,
                states,
                place_in_set: None,
                steps: None,
                problem: None,
            });
        }
    }

    fn message_description(
        &self,
        message_layout: &ParagraphLayout,
        at: Point,
    ) -> ControlDescription {
        ControlDescription {
            id: ControlId::new(self.id.control, MESSAGE_PART),
            parent: Some(self.id),
            role: Role::Text,
            label: self.message.clone().unwrap_or_default(),
            value: None,
            rect: Rect::new(
                at,
                Size::new(
                    message_layout.width(),
                    pixels_from_whole_u32(message_layout.height()),
                ),
            ),
            states: ControlStates::NONE,
            place_in_set: None,
            steps: None,
            problem: None,
        }
    }
}
