use std::collections::HashMap;
use std::time::Duration;

use notebook_editing::Patch;
use notebook_model::{BlockId, NoteBlock, NoteId, NotebookId, Time};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, MeasuredEnvironment, NoteHeight, NoteSummary, NoteToPut,
    NotebookToPut, Save, SavedChoices, SavedSidebars, SavedWindowPlace, StorageAnswer, StoreError,
    ViewportAnchorToSave,
};

use crate::open_library::OpenNotebook;

/// How long after the last edit unsaved blocks are saved.
pub const SAVE_DELAY: Duration = Duration::from_millis(800);

/// How long after storage refuses a save it is tried again.
pub const SAVE_RETRY_DELAY: Duration = Duration::from_secs(5);

/// What the notebook view knows that a save carries beside the blocks: the exact note heights and the viewport
/// anchor, in the text layout environment they were laid out in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewToSave {
    /// The text layout environment the heights were laid out in.
    pub environment: FingerprintedTextLayoutEnvironment,
    /// Every exact note height known. Those already saved in this environment are left out of the save.
    pub note_heights: Vec<NoteHeight>,
    /// The viewport anchor, saved when it moved since the last save or when the save writes blocks.
    pub viewport_anchor: Option<ViewportAnchorToSave>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Changes {
    notebooks: Vec<NotebookToPut>,
    notebooks_to_remove: Vec<NotebookId>,
    blocks: Vec<(BlockId, Option<NoteBlock>)>,
    block_places: HashMap<BlockId, usize>,
    notes: Vec<NoteId>,
    notes_deleted: Vec<NoteToPut>,
    notes_to_remove: Vec<NoteId>,
}

impl Changes {
    const fn is_empty(&self) -> bool {
        self.notebooks.is_empty()
            && self.notebooks_to_remove.is_empty()
            && self.blocks.is_empty()
            && self.notes.is_empty()
            && self.notes_deleted.is_empty()
            && self.notes_to_remove.is_empty()
    }

    fn put_notebook(&mut self, notebook: NotebookToPut) {
        self.notebooks.retain(|put| put.id != notebook.id);
        self.notebooks_to_remove
            .retain(|removed| *removed != notebook.id);
        self.notebooks.push(notebook);
    }

    fn remove_notebook(&mut self, notebook: NotebookId) {
        self.notebooks.retain(|put| put.id != notebook);
        if !self.notebooks_to_remove.contains(&notebook) {
            self.notebooks_to_remove.push(notebook);
        }
    }

    fn change_block(&mut self, block: BlockId, put: Option<NoteBlock>) {
        if let Some(&place) = self.block_places.get(&block) {
            self.blocks[place].1 = put;
        } else {
            self.block_places.insert(block, self.blocks.len());
            self.blocks.push((block, put));
        }
    }

    fn change_note(&mut self, note: NoteId) {
        self.notes_to_remove.retain(|removed| *removed != note);
        self.notes_deleted.retain(|deleted| deleted.id != note);
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn remove_note(&mut self, note: NoteId) {
        self.notes.retain(|changed| *changed != note);
        self.notes_deleted.retain(|deleted| deleted.id != note);
        if !self.notes_to_remove.contains(&note) {
            self.notes_to_remove.push(note);
        }
    }

    fn delete_note(&mut self, put: NoteToPut) {
        self.notes.retain(|changed| *changed != put.id);
        self.notes_to_remove.retain(|removed| *removed != put.id);
        self.notes_deleted.retain(|deleted| deleted.id != put.id);
        self.notes_deleted.push(put);
    }

    fn put_under(&mut self, newer: Self) {
        let mut merged = std::mem::take(self);
        for notebook in newer.notebooks {
            merged.put_notebook(notebook);
        }
        for notebook in newer.notebooks_to_remove {
            merged.remove_notebook(notebook);
        }
        for (block, put) in newer.blocks {
            merged.change_block(block, put);
        }
        for note in newer.notes {
            merged.change_note(note);
        }
        for put in newer.notes_deleted {
            merged.delete_note(put);
        }
        for note in newer.notes_to_remove {
            merged.remove_note(note);
        }
        *self = merged;
    }

    fn change_of(&self, block: BlockId) -> Option<&Option<NoteBlock>> {
        self.block_places
            .get(&block)
            .map(|&place| &self.blocks[place].1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SentSave {
    changes: Changes,
    environment: Option<FingerprintedTextLayoutEnvironment>,
    note_heights: Vec<NoteHeight>,
    viewport_anchor: Option<ViewportAnchorToSave>,
    window_place: Option<SavedWindowPlace>,
    text_size: Option<u32>,
    sidebars: Option<SavedSidebars>,
    choices: Option<SavedChoices>,
    sent_at: Time,
}

/// What is unsaved, what a save sent is waiting on, and when the next save is due.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saving {
    unsaved: Changes,
    sent: Option<SentSave>,
    last_edit: Option<Time>,
    retry_at: Option<Time>,
    heights_environment: Option<FingerprintedTextLayoutEnvironment>,
    saved_heights: HashMap<NoteId, u32>,
    saved_anchor: Option<ViewportAnchorToSave>,
    window_place: Option<SavedWindowPlace>,
    saved_window_place: Option<SavedWindowPlace>,
    saved_text_size: Option<u32>,
    unsaved_text_size: Option<(u32, Time)>,
    sidebars: Option<SavedSidebars>,
    saved_sidebars: Option<SavedSidebars>,
    choices: Option<SavedChoices>,
    saved_choices: Option<SavedChoices>,
}

impl Saving {
    pub fn take_in_launch(
        &mut self,
        notebook: &OpenNotebook,
        environment: Option<FingerprintedTextLayoutEnvironment>,
    ) {
        self.heights_environment = environment;
        self.saved_heights = notebook
            .notes
            .iter()
            .filter_map(|summary| Some((summary.id, summary.height?)))
            .collect();
        self.saved_anchor = notebook.viewport_anchor.and_then(|anchor| {
            Some(ViewportAnchorToSave {
                notebook: notebook.id,
                block: anchor.block,
                distance_below_viewport_top: anchor.distance_below_viewport_top?,
                height_above_in_note: anchor.height_above_in_note,
            })
        });
    }

    pub const fn take_in_window_place(&mut self, place: Option<SavedWindowPlace>) {
        self.saved_window_place = place;
    }

    pub const fn saved_window_place(&self) -> Option<SavedWindowPlace> {
        self.saved_window_place
    }

    pub const fn place_window(&mut self, place: SavedWindowPlace) {
        self.window_place = Some(place);
    }

    pub const fn take_in_sidebars(&mut self, sidebars: SavedSidebars) {
        self.saved_sidebars = Some(sidebars);
    }

    pub fn saved_sidebars(&self) -> SavedSidebars {
        self.saved_sidebars.unwrap_or_default()
    }

    pub const fn keep_sidebars(&mut self, sidebars: SavedSidebars) {
        self.sidebars = Some(sidebars);
    }

    pub const fn take_in_choices(&mut self, choices: Option<SavedChoices>) {
        self.saved_choices = choices;
    }

    pub const fn saved_choices(&self) -> Option<SavedChoices> {
        self.saved_choices
    }

    pub const fn choices_to_keep(&self) -> SavedChoices {
        match (self.choices, self.saved_choices) {
            (Some(choices), _) | (None, Some(choices)) => choices,
            (None, None) => SavedChoices {
                dates_read_as_relative: false,
                current_notebook: None,
                note_order: notebook_model::NoteOrder::Written,
            },
        }
    }

    pub const fn keep_choices(&mut self, choices: SavedChoices) {
        self.choices = Some(choices);
    }

    pub fn note_new_notebook(&mut self, notebook: NotebookToPut) {
        self.unsaved.put_notebook(notebook);
    }

    pub fn note_notebook_put(&mut self, notebook: NotebookToPut, time: Time) {
        self.unsaved.put_notebook(notebook);
        self.last_edit = Some(time);
    }

    pub fn note_notebook_removed(&mut self, notebook: NotebookId, time: Time) {
        self.unsaved.remove_notebook(notebook);
        self.last_edit = Some(time);
    }

    pub fn note_note_deleted(&mut self, put: NoteToPut, time: Time) {
        self.unsaved.delete_note(put);
        self.saved_heights.remove(&put.id);
        self.last_edit = Some(time);
    }

    pub fn note_note_restored(&mut self, note: NoteId, time: Time) {
        self.unsaved.change_note(note);
        self.last_edit = Some(time);
    }

    pub fn note_note_removed(&mut self, note: NoteId, time: Time) {
        self.unsaved.remove_note(note);
        self.saved_heights.remove(&note);
        self.last_edit = Some(time);
    }

    pub fn note_edit(&mut self, patch: &Patch, removed: &[NoteBlock], time: Time) {
        for put in &patch.put {
            self.unsaved.change_block(put.block.id(), Some(put.clone()));
            self.unsaved.change_note(put.note);
            self.saved_heights.remove(&put.note);
        }
        for old in removed {
            self.unsaved.change_block(old.block.id(), None);
            self.unsaved.change_note(old.note);
            self.saved_heights.remove(&old.note);
        }
        for &note in &patch.remove_notes {
            self.unsaved.remove_note(note);
        }
        self.last_edit = Some(time);
    }

    pub fn note_note_dates_change(&mut self, note: NoteId, time: Time) {
        self.unsaved.change_note(note);
        self.last_edit = Some(time);
    }

    pub const fn take_in_saved_text_size(&mut self, text_size: Option<u32>) {
        self.saved_text_size = text_size;
    }

    pub const fn note_text_size(&mut self, text_size: u32, time: Time) {
        self.unsaved_text_size = Some((text_size, time));
    }

    pub fn text_size(&self) -> Option<u32> {
        self.unsaved_text_size
            .map(|(text_size, _)| text_size)
            .or_else(|| self.sent.as_ref().and_then(|sent| sent.text_size))
            .or(self.saved_text_size)
    }

    pub const fn last_edit(&self) -> Option<Time> {
        self.last_edit
    }

    pub fn due(&self) -> Option<Time> {
        let edit = self.last_edit.filter(|_| !self.unsaved.is_empty());
        let text_size_change = self.unsaved_text_size.map(|(_, time)| time);
        let last_change = edit.max(text_size_change)?;
        Some(last_change.after(SAVE_DELAY)).max(self.retry_at)
    }

    /// Whether a block, note or notebook is unsaved, or sent and not answered yet.
    pub fn holds_unsaved_content(&self) -> bool {
        !self.unsaved.is_empty()
            || self
                .sent
                .as_ref()
                .is_some_and(|sent| !sent.changes.is_empty())
    }

    pub fn holds(&self, block: BlockId) -> bool {
        self.unsaved.change_of(block).is_some()
            || self
                .sent
                .as_ref()
                .is_some_and(|sent| sent.changes.change_of(block).is_some())
    }

    pub fn put_over_stored(&self, blocks: &mut Vec<NoteBlock>) {
        let change_of = |block| {
            self.unsaved.change_of(block).or_else(|| {
                self.sent
                    .as_ref()
                    .and_then(|sent| sent.changes.change_of(block))
            })
        };
        blocks.retain_mut(|note_block| match change_of(note_block.block.id()) {
            Some(Some(put)) => {
                note_block.clone_from(put);
                true
            }
            Some(None) => false,
            None => true,
        });
    }

    pub fn save_to_send(
        &mut self,
        notebook: &OpenNotebook,
        view: Option<ViewToSave>,
        now: Time,
    ) -> Option<Save> {
        let changes = std::mem::take(&mut self.unsaved);
        let environment = view.as_ref().map(|view| view.environment);
        let note_heights = self.note_heights_to_send(view.as_ref());
        let viewport_anchor = view
            .and_then(|view| view.viewport_anchor)
            .filter(|anchor| !changes.blocks.is_empty() || self.saved_anchor != Some(*anchor));
        let text_size = self.text_size_to_send();
        let window_place = self.window_place_to_send();
        let sidebars = self
            .sidebars
            .filter(|sidebars| self.saved_sidebars != Some(*sidebars));
        let choices = self
            .choices
            .filter(|choices| self.saved_choices != Some(*choices));
        if changes.is_empty()
            && note_heights.is_empty()
            && viewport_anchor.is_none()
            && text_size.is_none()
            && window_place.is_none()
            && sidebars.is_none()
            && choices.is_none()
        {
            return None;
        }
        let save = Save {
            environment: environment.map(|environment| MeasuredEnvironment {
                environment,
                used_at: now,
            }),
            note_heights: note_heights.clone(),
            viewport_anchor,
            window_place,
            text_size,
            sidebars,
            choices,
            ..content_to_put(&changes, notebook)
        };
        self.sent = Some(SentSave {
            changes,
            environment,
            note_heights,
            viewport_anchor,
            window_place,
            text_size,
            sidebars,
            choices,
            sent_at: now,
        });
        Some(save)
    }

    fn note_heights_to_send(&self, view: Option<&ViewToSave>) -> Vec<NoteHeight> {
        let Some(view) = view else {
            return Vec::new();
        };
        let same_environment = Some(view.environment) == self.heights_environment;
        view.note_heights
            .iter()
            .filter(|height| {
                !same_environment || self.saved_heights.get(&height.note) != Some(&height.height)
            })
            .copied()
            .collect()
    }

    fn text_size_to_send(&mut self) -> Option<u32> {
        self.unsaved_text_size
            .take()
            .map(|(text_size, _)| text_size)
            .filter(|text_size| self.saved_text_size != Some(*text_size))
    }

    fn window_place_to_send(&self) -> Option<SavedWindowPlace> {
        self.window_place
            .filter(|place| self.saved_window_place != Some(*place))
    }

    pub fn take_in_answer(&mut self, answer: &Result<StorageAnswer, StoreError>) {
        let Some(sent) = self.sent.take() else {
            return;
        };
        if answer.is_err() {
            let mut unsaved = sent.changes;
            unsaved.put_under(std::mem::take(&mut self.unsaved));
            self.unsaved = unsaved;
            if let Some(text_size) = sent.text_size {
                self.unsaved_text_size
                    .get_or_insert((text_size, sent.sent_at));
            }
            self.retry_at = Some(sent.sent_at.after(SAVE_RETRY_DELAY));
            return;
        }
        self.retry_at = None;
        if sent.environment.is_some() && sent.environment != self.heights_environment {
            self.heights_environment = sent.environment;
            self.saved_heights.clear();
        }
        for height in sent.note_heights {
            self.saved_heights.insert(height.note, height.height);
        }
        if sent.viewport_anchor.is_some() {
            self.saved_anchor = sent.viewport_anchor;
        }
        if sent.window_place.is_some() {
            self.saved_window_place = sent.window_place;
        }
        if sent.text_size.is_some() {
            self.saved_text_size = sent.text_size;
        }
        if sent.sidebars.is_some() {
            self.saved_sidebars = sent.sidebars;
        }
        if sent.choices.is_some() {
            self.saved_choices = sent.choices;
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
            .chain(changes.notes_deleted.iter().copied())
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
