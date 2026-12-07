use geometry::{Rect, Size};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, PlaceInSet,
    Role,
};
use notebook_model::NoteId;

use crate::headers::{HeaderNote, InfoSidebarLook, ShownHeader, shown_headers};

const HEADER_CONTROL: &str = "note header";
const NOTE_ACTIONS: &str = "Note Actions";
const HEADER_LABEL: &str = "Note Dates";
const PARTS_OF_A_HEADER: u64 = 4;

/// The info sidebar's headers as they show at a moment, as the app keeps them.
///
/// The app describes them, opens a note's actions from them and moves the keyboard's focus among them, while the
/// sidebar's views draw them and take their presses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InfoSidebar {
    headers: Vec<ShownHeader>,
    clip: Rect,
    note_actions_size: Size,
    note_count: usize,
}

impl InfoSidebar {
    /// The headers of `notes` as `look` lays them out, in a notebook of `note_count` notes.
    #[must_use]
    pub fn new(notes: &[HeaderNote], look: &InfoSidebarLook, note_count: usize) -> Self {
        Self {
            headers: shown_headers(notes, look),
            clip: look.clip(),
            note_actions_size: look.note_actions_size(),
            note_count,
        }
    }

    /// Where the Note Actions button of `note`'s header shows, while its header does.
    #[must_use]
    pub fn note_actions_button(&self, note: NoteId) -> Option<Rect> {
        let header = self.headers.iter().find(|header| header.note == note)?;
        self.note_actions_shown(header)
    }

    fn note_actions_shown(&self, header: &ShownHeader) -> Option<Rect> {
        header
            .note_actions_rect(self.note_actions_size)
            .overlap(self.clip)
    }

    /// The note whose header's Note Actions button is described with `id`.
    #[must_use]
    pub fn note_of_actions_button(&self, id: ControlId) -> Option<NoteId> {
        self.headers
            .iter()
            .find(|header| ControlId::new(HEADER_CONTROL, note_actions_part(header.number)) == id)
            .map(|header| header.note)
    }

    /// The id the Note Actions button of `note`'s header is described with, while its header shows.
    #[must_use]
    pub fn note_actions_button_id(&self, note: NoteId) -> Option<ControlId> {
        let header = self.headers.iter().find(|header| header.note == note)?;
        Some(note_actions_button(header.number))
    }

    /// Describes each header as a group of its note's place in the notebook, inside `parent`, holding a button for
    /// each date line whose value is the date in words, and its Note Actions menu button, expanded while `expanded`'s
    /// actions are open.
    pub fn describe(
        &self,
        parent: ControlId,
        expanded: Option<NoteId>,
        descriptions: &mut ControlDescriptions,
    ) {
        for header in &self.headers {
            let number = u64::try_from(header.number).unwrap_or(u64::MAX);
            let id = ControlId::new(HEADER_CONTROL, number.saturating_mul(PARTS_OF_A_HEADER));
            descriptions.push(ControlDescription {
                id,
                parent: Some(parent),
                role: Role::Group,
                label: HEADER_LABEL.to_owned(),
                value: None,
                rect: self.clipped(header.place),
                states: ControlStates::NONE,
                place_in_set: Some(PlaceInSet {
                    number: header.number,
                    count: self.note_count,
                }),
                problem: None,
            });
            for (index, line) in header.lines.iter().enumerate() {
                descriptions.push(ControlDescription {
                    id: ControlId::new(
                        HEADER_CONTROL,
                        number.saturating_mul(PARTS_OF_A_HEADER)
                            + u64::try_from(index).unwrap_or(0)
                            + 1,
                    ),
                    parent: Some(id),
                    role: Role::Button,
                    label: line.label.to_owned(),
                    value: Some(line.date.clone()),
                    rect: self.clipped(header.line_rect(index)),
                    states: ControlStates::NONE,
                    place_in_set: None,
                    problem: None,
                });
            }
            if let Some(rect) = self.note_actions_shown(header) {
                descriptions.push(ControlDescription {
                    id: ControlId::new(HEADER_CONTROL, note_actions_part(header.number)),
                    parent: Some(id),
                    role: Role::MenuButton,
                    label: NOTE_ACTIONS.to_owned(),
                    value: None,
                    rect,
                    states: ControlStates::NONE
                        .with_if(ControlState::Expanded, expanded == Some(header.note)),
                    place_in_set: None,
                    problem: None,
                });
            }
        }
    }

    fn clipped(&self, rect: Rect) -> Rect {
        rect.overlap(self.clip)
            .unwrap_or_else(|| Rect::new(rect.origin, Size::new(0.0, 0.0)))
    }
}

pub const fn note_actions_button(number: usize) -> ControlId {
    ControlId::new(HEADER_CONTROL, note_actions_part(number))
}

/// Whether `id` is the id a note header's Note Actions button is described with, whichever header it is in.
#[must_use]
pub fn is_note_actions_button(id: ControlId) -> bool {
    id.control == HEADER_CONTROL && id.part % PARTS_OF_A_HEADER == NOTE_ACTIONS_PART_IN_A_HEADER
}

const NOTE_ACTIONS_PART_IN_A_HEADER: u64 = 3;

const fn note_actions_part(number: usize) -> u64 {
    (number as u64).saturating_mul(PARTS_OF_A_HEADER) + NOTE_ACTIONS_PART_IN_A_HEADER
}
