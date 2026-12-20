use std::collections::HashMap;
use std::time::Duration;

use notebook_editing::Patch;
use notebook_model::{BlockId, NoteBlock, NoteId, NotebookId, Time};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, MeasuredEnvironment, NoteHeight, NoteSummary, NoteToPut,
    NotebookToPut, RequestNumber, Save, SavedChoices, SavedSidebars, SavedWindowPlace,
    StorageAnswer, StoreError, ViewportAnchorToSave,
};

use crate::open_library::OpenNotebook;

mod changes;

use changes::Changes;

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

/// The request a save is sent as, and when.
#[derive(Clone, Copy, Debug)]
pub struct SaveRequest {
    pub number: RequestNumber,
    pub sent_at: Time,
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

/// What is unsaved, what each save sent and not answered yet carries, and when the next save is due.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saving {
    unsaved: Changes,
    sent: Vec<(RequestNumber, SentSave)>,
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
    pub save_written: bool,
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

    pub fn keep_new_notebook(&mut self, notebook: NotebookToPut) {
        self.unsaved.put_notebook(notebook);
    }

    pub fn keep_notebook_put(&mut self, notebook: NotebookToPut, time: Time) {
        self.unsaved.put_notebook(notebook);
        self.last_edit = Some(time);
    }

    pub fn keep_notebook_removed(&mut self, notebook: NotebookId, time: Time) {
        self.unsaved.remove_notebook(notebook);
        self.last_edit = Some(time);
    }

    pub fn keep_note_put_outside(&mut self, put: NoteToPut, time: Time) {
        self.unsaved.put_note_outside(put);
        self.saved_heights.remove(&put.id);
        self.last_edit = Some(time);
    }

    pub fn keep_blocks_copied(&mut self, blocks: &[NoteBlock], time: Time) {
        for put in blocks {
            self.unsaved.change_block(put.block.id(), Some(put.clone()));
        }
        self.last_edit = Some(time);
    }

    pub fn keep_note_restored(&mut self, note: NoteId, time: Time) {
        self.unsaved.change_note(note);
        self.last_edit = Some(time);
    }

    pub fn keep_note_removed(&mut self, note: NoteId, time: Time) {
        self.unsaved.remove_note(note);
        self.saved_heights.remove(&note);
        self.last_edit = Some(time);
    }

    pub fn keep_edit(&mut self, patch: &Patch, removed: &[NoteBlock], time: Time) {
        for put in &patch.put {
            self.unsaved.change_block(put.block.id(), Some(put.clone()));
            self.unsaved.change_note(put.note);
            self.saved_heights.remove(&put.note);
        }
        for &block in &patch.remove {
            self.unsaved.change_block(block, None);
        }
        for old in removed {
            self.unsaved.change_note(old.note);
            self.saved_heights.remove(&old.note);
        }
        for &note in &patch.remove_notes {
            self.unsaved.remove_note(note);
        }
        self.last_edit = Some(time);
    }

    pub fn keep_note_dates_change(&mut self, note: NoteId, time: Time) {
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
            .or_else(|| self.sent.iter().rev().find_map(|(_, sent)| sent.text_size))
            .or(self.saved_text_size)
    }

    pub const fn last_edit(&self) -> Option<Time> {
        self.last_edit
    }

    /// When the next save is due: a short delay after the last change of content or of the text size, and no
    /// sooner than the retry of a save storage refused, whatever that save held. `None` when nothing waits.
    pub fn due(&self) -> Option<Time> {
        let edit = self.last_edit.filter(|_| !self.unsaved.is_empty());
        let text_size_change = self.unsaved_text_size.map(|(_, time)| time);
        let after_last_change = edit
            .max(text_size_change)
            .map(|last_change| last_change.after(SAVE_DELAY));
        after_last_change.max(self.retry_at)
    }

    /// Whether a block, note or notebook is unsaved, or sent and not answered yet.
    pub fn holds_unsaved_content(&self) -> bool {
        !self.unsaved.is_empty() || self.sent.iter().any(|(_, sent)| !sent.changes.is_empty())
    }

    /// Whether a note is unsaved, or sent and not answered yet: its blocks, its dates or the note itself.
    pub fn holds_note(&self, note: NoteId) -> bool {
        let holds_in = |changes: &Changes| {
            changes.notes.contains(&note)
                || changes.notes_to_remove.contains(&note)
                || changes
                    .notes_outside
                    .iter()
                    .any(|outside| outside.id == note)
                || changes
                    .blocks
                    .iter()
                    .any(|(_, put)| put.as_ref().is_some_and(|put| put.note == note))
        };
        holds_in(&self.unsaved) || self.sent.iter().any(|(_, sent)| holds_in(&sent.changes))
    }

    /// Whether any notebook is put or removed unsaved, or sent and not answered yet, as a rename, a new notebook or
    /// a removed one is.
    pub fn holds_a_notebook_change(&self) -> bool {
        let holds_in = |changes: &Changes| {
            !changes.notebooks.is_empty() || !changes.notebooks_to_remove.is_empty()
        };
        holds_in(&self.unsaved) || self.sent.iter().any(|(_, sent)| holds_in(&sent.changes))
    }

    pub fn holds(&self, block: BlockId) -> bool {
        self.change_of(block).is_some()
    }

    /// Whether the last change to `block` that is unsaved, or sent and not answered yet, removes it.
    pub fn removes(&self, block: BlockId) -> bool {
        self.change_of(block).is_some_and(Option::is_none)
    }

    fn change_of(&self, block: BlockId) -> Option<&Option<NoteBlock>> {
        self.unsaved.change_of(block).or_else(|| {
            self.sent
                .iter()
                .rev()
                .find_map(|(_, sent)| sent.changes.change_of(block))
        })
    }

    pub fn put_over_stored(&self, blocks: &mut Vec<NoteBlock>) {
        blocks.retain_mut(|note_block| match self.change_of(note_block.block.id()) {
            Some(Some(put)) => {
                note_block.clone_from(put);
                true
            }
            Some(None) => false,
            None => true,
        });
    }

    /// The save of what is unsaved, to be sent as `request`, kept as sent until its answer is taken in.
    pub fn save_to_send(
        &mut self,
        notebook: &OpenNotebook,
        view: Option<ViewToSave>,
        request: SaveRequest,
    ) -> Option<Save> {
        let SaveRequest {
            number,
            sent_at: now,
        } = request;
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
            self.retry_at = None;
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
        self.sent.push((
            number,
            SentSave {
                changes,
                environment,
                note_heights,
                viewport_anchor,
                window_place,
                text_size,
                sidebars,
                choices,
                sent_at: now,
            },
        ));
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

    /// Takes in storage's answer to the save sent as the request `number`. A refused save's changes are unsaved
    /// again, under every change made or sent since, which are newer.
    pub fn take_in_answer(
        &mut self,
        number: RequestNumber,
        answer: &Result<StorageAnswer, StoreError>,
    ) {
        let Some(place) = self.sent.iter().position(|(sent, _)| *sent == number) else {
            return;
        };
        let (_, sent) = self.sent.remove(place);
        if answer.is_err() {
            self.keep_unsaved_again(number, sent);
            return;
        }
        self.retry_at = None;
        self.save_written = true;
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

    /// Puts the next save off until a refused save made at `now` would be tried again, for a save that cannot be
    /// sent, while an edit or a text size is unsaved; with nothing unsaved, no save waits.
    pub fn put_off(&mut self, now: Time) {
        let holds_unsaved = !self.unsaved.is_empty() || self.unsaved_text_size.is_some();
        self.retry_at = holds_unsaved.then(|| now.after(SAVE_RETRY_DELAY));
    }

    /// Makes what every save sent and not answered yet holds unsaved again, as if storage refused each, for when no
    /// answer can come.
    pub fn take_back_unanswered(&mut self) {
        while let Some((number, sent)) = self.sent.pop() {
            self.keep_unsaved_again(number, sent);
        }
    }

    fn keep_unsaved_again(&mut self, number: RequestNumber, sent: SentSave) {
        let mut unsaved = sent.changes;
        let mut text_size_sent_later = false;
        for (_, newer) in self.sent.iter().filter(|(other, _)| other.0 > number.0) {
            unsaved.forget_what_is_in(&newer.changes);
            text_size_sent_later |= newer.text_size.is_some();
        }
        unsaved.put_under(std::mem::take(&mut self.unsaved));
        self.unsaved = unsaved;
        if let Some(text_size) = sent.text_size.filter(|_| !text_size_sent_later) {
            self.unsaved_text_size
                .get_or_insert((text_size, sent.sent_at));
        }
        self.retry_at = Some(sent.sent_at.after(SAVE_RETRY_DELAY));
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
