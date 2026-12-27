use notebook_model::{IgnoredWords, NoteId, Time};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, MeasuredEnvironment, NoteHeight, NoteSummary, NoteToPut,
    Save, SavedChoices, SavedSidebars, SavedWindowPlace, ViewportAnchorToSave,
};

use super::changes::Changes;
use super::leaving::Leaving;
use super::setting_rows::SettingRows;
use crate::open_library::OpenNotebook;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SentSave {
    pub(super) changes: Changes,
    pub(super) environment: Option<FingerprintedTextLayoutEnvironment>,
    pub(super) note_heights: Vec<NoteHeight>,
    pub(super) viewport_anchor: Option<ViewportAnchorToSave>,
    pub(super) window_place: Option<SavedWindowPlace>,
    pub(super) settings: SettingRows,
    pub(super) ignored_words: IgnoredWords,
    pub(super) sidebars: Option<SavedSidebars>,
    pub(super) choices: Option<SavedChoices>,
    pub(super) leaving: Leaving,
    pub(super) last_in_use: Time,
    pub(super) sent_at: Time,
}

impl SentSave {
    pub(super) fn holds_nothing(&self) -> bool {
        self.changes.is_empty()
            && self.note_heights.is_empty()
            && self.viewport_anchor.is_none()
            && self.settings.is_empty()
            && self.ignored_words.is_empty()
            && self.window_place.is_none()
            && self.sidebars.is_none()
            && self.choices.is_none()
            && self.leaving == Leaving::No
    }

    pub(super) fn save(&self, notebook: &OpenNotebook) -> Save {
        Save {
            environment: self.environment.map(|environment| MeasuredEnvironment {
                environment,
                used_at: self.sent_at,
            }),
            note_heights: self.note_heights.clone(),
            viewport_anchor: self.viewport_anchor,
            window_place: self.window_place,
            settings: self.settings.clone().into_writes(),
            ignored_words: self.ignored_words.clone(),
            sidebars: self.sidebars,
            choices: self.choices,
            last_in_use: Some(self.last_in_use),
            ..content_to_put(&self.changes, notebook)
        }
    }
}

fn content_to_put(changes: &Changes, notebook: &OpenNotebook) -> Save {
    Save {
        notebooks: changes.notebooks.clone(),
        notebooks_to_remove: changes.notebooks_to_remove.clone(),
        notes: changes
            .notes
            .iter()
            .filter_map(|note| note_to_put(notebook, *note))
            .chain(changes.notes_outside.iter().copied())
            .collect(),
        blocks: changes
            .blocks
            .iter()
            .filter_map(|(_, put)| put.clone())
            .collect(),
        blocks_to_remove: changes
            .blocks
            .iter()
            .filter(|(_, put)| put.is_none())
            .map(|(block, _)| *block)
            .collect(),
        notes_to_remove: changes.notes_to_remove.clone(),
        ..Save::default()
    }
}

fn note_to_put(notebook: &OpenNotebook, note: NoteId) -> Option<NoteToPut> {
    let summary: &NoteSummary = notebook.notes.iter().find(|summary| summary.id == note)?;
    Some(NoteToPut {
        id: summary.id,
        notebook: notebook.id,
        created: summary.created,
        modified: summary.modified,
        written: summary.written,
        deleted: None,
    })
}
