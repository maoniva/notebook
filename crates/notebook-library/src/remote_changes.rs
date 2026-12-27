use std::cmp::Ordering;

use notebook_editing::{NotePlace, NotesGoneOrCome, Patch, PutNote, WrittenBlock};
use notebook_model::{
    BlockId, NoteBlock, NoteId, SettingsHolder, TextPosition, TextSelection, Time,
};
use notebook_store::{
    Content, ContentId, DeletedNote, RemoteChange, RemoteChangeWritten, StorageAnswer,
    StorageRequest, StoreError, StoredNote,
};

use crate::deleted_notes::put_deleted_note_in_order;
use crate::open_library::{AwaitedAnswer, OpenLibrary};
use crate::saving::ViewToSave;

/// What storage wrote of a remote change, and the patch that brings the open library in step with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteChangeTaken {
    /// The items storage refused, for the engine to read and merge again.
    pub refused: Vec<ContentId>,
    /// The blocks of the open notebook the change puts, whether or not they are loaded: what to lay out again. It is
    /// not an undo step.
    pub put: Vec<NoteBlock>,
    /// The loaded blocks the change removes or moves.
    pub remove: Vec<BlockId>,
    /// The notes the open notebook gains.
    pub put_notes: Vec<NoteId>,
    /// The notes the open notebook loses.
    pub remove_notes: Vec<NoteId>,
    /// The notes of the open notebook whose summary the change gave anew.
    pub changed_notes: Vec<NoteId>,
    written: Option<RemoteChangeWritten>,
}

impl RemoteChangeTaken {
    /// Whether storage wrote synced settings, of the library or of a notebook, whose record carries its settings.
    #[must_use]
    pub fn writes_settings(&self) -> bool {
        (self.written.iter().flat_map(|written| &written.written))
            .any(|item| matches!(item.id, ContentId::LibrarySettings | ContentId::Notebook(_)))
    }
}

#[derive(Default)]
struct Changed {
    put: Vec<NoteBlock>,
    remove: Vec<BlockId>,
    put_notes: Vec<NoteId>,
    remove_notes: Vec<NoteId>,
}

#[derive(Debug)]
pub enum RemoteChangeAnswer {
    Written(RemoteChangeWritten),
    NotWritten,
}

impl OpenLibrary {
    /// Takes in a change from another device: when it meets an unsaved edit, to a note or block the change names, an
    /// unsaved synced setting of the library or of a notebook the change names, or any unsaved notebook change, since
    /// storage answers a change it writes with every notebook as stored and names are unique across notebooks, or when
    /// it removes a notebook while a block or note is unsaved, which may be the notebook's, it first saves every
    /// unsaved edit, as an ordinary save with what `view` holds, so that the two never meet; a change that meets none
    /// saves nothing. It then sends storage the change and waits for its answer; and gives what storage wrote and
    /// refused, with the patch [`OpenLibrary::apply_remote`] applies.
    ///
    /// When storage refuses that save, the change still meets an unsaved edit: it is not sent, and every item is
    /// refused, for the engine to read and merge again once the edit is saved. A failure of storage refuses every
    /// item too.
    pub fn write_remote_change(
        &mut self,
        change: RemoteChange,
        view: Option<ViewToSave>,
        now: Time,
    ) -> RemoteChangeTaken {
        let ids: Vec<ContentId> = change.items.iter().map(|item| item.id).collect();
        self.remote_written = None;
        if self.unsaved_meets(&change) {
            self.save(view, now);
        }
        if !self.unsaved_meets(&change) {
            self.send(
                StorageRequest::ApplyRemoteChange(Box::new(change)),
                AwaitedAnswer::RemoteChange,
            );
            self.wait_for_replies();
        }
        match self.remote_written.take() {
            Some(RemoteChangeAnswer::Written(written)) => self.patch_of_remote_change(written),
            Some(RemoteChangeAnswer::NotWritten) | None => RemoteChangeTaken {
                refused: ids,
                put: Vec::new(),
                remove: Vec::new(),
                put_notes: Vec::new(),
                remove_notes: Vec::new(),
                changed_notes: Vec::new(),
                written: None,
            },
        }
    }

    pub(crate) fn take_in_remote_written(&mut self, answer: Result<StorageAnswer, StoreError>) {
        self.remote_written = Some(match answer {
            Ok(StorageAnswer::RemoteChangeWritten(written)) => {
                RemoteChangeAnswer::Written(*written)
            }
            Ok(_) | Err(_) => RemoteChangeAnswer::NotWritten,
        });
    }

    fn unsaved_meets(&self, change: &RemoteChange) -> bool {
        let holds_setting_of = |holder| self.saving.holds_synced_setting_of(holder);
        self.saving.holds_a_notebook_change()
            || change
                .items
                .iter()
                .any(|item| match (&item.id, &item.value) {
                    (ContentId::Notebook(notebook), value) => {
                        holds_setting_of(SettingsHolder::Notebook(*notebook))
                            || (value.is_none() && self.saving.holds_unsaved_content())
                    }
                    (ContentId::LibrarySettings, _) => holds_setting_of(SettingsHolder::Library),
                    (ContentId::Note(note), _) => self.saving.holds_note(*note),
                    (ContentId::Block(block), value) => {
                        let note_now = self.loaded_note_block(*block).map(|loaded| loaded.note);
                        let note_then = match value {
                            Some(Content::Block(note_block)) => Some(note_block.note),
                            _ => None,
                        };
                        self.saving.holds(*block)
                            || note_now.is_some_and(|note| self.saving.holds_note(note))
                            || note_then.is_some_and(|note| self.saving.holds_note(note))
                    }
                })
    }

    fn patch_of_remote_change(&self, written: RemoteChangeWritten) -> RemoteChangeTaken {
        let mut patch = Changed::default();
        let mut changed_notes = Vec::new();
        if let Some(notebook) = self.notebook.as_ref() {
            for (note, stored) in &written.notes {
                let in_open = stored
                    .as_ref()
                    .filter(|stored| stored.notebook == notebook.id && stored.deleted.is_none());
                let held = notebook.notes.iter().any(|summary| summary.id == *note);
                match (held, in_open) {
                    (true, Some(_)) => changed_notes.push(*note),
                    (true, None) => {
                        patch.remove_notes.push(*note);
                        patch.remove.extend(
                            self.loaded_blocks
                                .iter()
                                .filter(|loaded| loaded.note == *note)
                                .map(|loaded| loaded.block.id()),
                        );
                    }
                    (false, Some(_)) => {
                        patch.put_notes.push(*note);
                        changed_notes.push(*note);
                    }
                    (false, None) => {}
                }
            }
            for item in &written.written {
                let ContentId::Block(block) = item.id else {
                    continue;
                };
                let put = match &item.value {
                    Some(Content::Block(note_block)) => Some(note_block),
                    _ => None,
                };
                let loaded = self.loaded_note_block(block);
                let goes_in_open = put.filter(|put| {
                    changed_notes.contains(&put.note)
                        || (!patch.remove_notes.contains(&put.note)
                            && notebook.notes.iter().any(|summary| summary.id == put.note))
                });
                if loaded.is_some() && !patch.remove.contains(&block) {
                    patch.remove.push(block);
                }
                if let Some(put) = goes_in_open {
                    patch.remove.retain(|removed| *removed != block);
                    patch.put.push(put.clone());
                }
            }
        }
        RemoteChangeTaken {
            refused: written.refused.clone(),
            put: patch.put,
            remove: patch.remove,
            put_notes: patch.put_notes,
            remove_notes: patch.remove_notes,
            changed_notes,
            written: Some(written),
        }
    }

    /// Applies to the open library what storage wrote of a remote change, as [`OpenLibrary::write_remote_change`]
    /// gave it: the synced settings of the library and of each notebook it names, the notebooks, the summaries of its
    /// notes, and the blocks it puts and removes among the loaded blocks, where the loaded blocks reach. A loaded
    /// block the change puts is always replaced or removed: replaced where it is when it keeps its note and its order
    /// key, and removed when its new place is not one the loaded blocks reach, so no loaded block holds what storage
    /// no longer holds. Nothing it applies is unsaved, and it is no undo step: it cuts the undo history at the steps
    /// that name a block it changed, and lets go of the steps that can no longer be made since a note left or came,
    /// or that would leave a note with no block, as [`UndoSteps::cut_at_remote_change`] does; settings cut none.
    ///
    /// A note the change brings into the open notebook breaks the loaded blocks where its own are not loaded, so the
    /// loaded blocks then keep only the run in the note order beside `kept`, as for a note restored on this device.
    ///
    /// [`UndoSteps::cut_at_remote_change`]: notebook_editing::UndoSteps::cut_at_remote_change
    pub fn apply_remote(&mut self, taken: &RemoteChangeTaken, kept: Option<BlockId>) {
        let Some(written) = taken.written.as_ref() else {
            return;
        };
        self.follow_remote_settings(written);
        let written_blocks: Vec<WrittenBlock<'_>> = (written.written.iter())
            .filter_map(|item| match item.id {
                ContentId::Block(block) => Some(match &item.value {
                    Some(Content::Block(note_block)) => WrittenBlock::Put(note_block),
                    _ => WrittenBlock::Removed(block),
                }),
                ContentId::Notebook(_) | ContentId::Note(_) | ContentId::LibrarySettings => None,
            })
            .collect();
        let mut gone = taken.remove_notes.clone();
        gone.extend(self.follow_notes_deleted_by_steps(written));
        let notes = self.follow_remote_notes(written);
        let note_block_counts = self.note_block_counts();
        self.undo_steps.cut_at_remote_change(
            &written_blocks,
            NotesGoneOrCome {
                gone: &gone,
                come: &taken.put_notes,
            },
            &note_block_counts,
        );
        let Some(notes) = notes else {
            return;
        };
        self.apply_remote_blocks(taken, &notes);
        if !taken.put_notes.is_empty() {
            self.keep_run_after_notes_moved(kept);
        }
    }

    fn follow_remote_settings(&mut self, written: &RemoteChangeWritten) {
        for item in &written.written {
            let (holder, stored) = match (&item.id, &item.value) {
                (ContentId::LibrarySettings, Some(Content::LibrarySettings(settings))) => {
                    (SettingsHolder::Library, settings.clone())
                }
                (ContentId::Notebook(notebook), Some(Content::Notebook(synced))) => {
                    (SettingsHolder::Notebook(*notebook), synced.settings.clone())
                }
                (ContentId::Notebook(notebook), None) => {
                    self.drop_settings_of(SettingsHolder::Notebook(*notebook));
                    continue;
                }
                _ => continue,
            };
            self.saving.take_in_remote_settings(holder, &stored);
            if let Some(settings) = self.settings.as_mut() {
                settings.take_remote(holder, stored);
            }
        }
    }

    pub(crate) fn drop_settings_of(&mut self, holder: SettingsHolder) {
        self.saving.drop_settings_of(holder);
        if let Some(settings) = self.settings.as_mut() {
            settings.drop_values_of(holder);
        }
    }

    fn follow_notes_deleted_by_steps(&mut self, written: &RemoteChangeWritten) -> Vec<NoteId> {
        let open = self.notebook.as_ref().map(|notebook| notebook.id);
        let mut gone = Vec::new();
        for (note, stored) in &written.notes {
            let Some(place) =
                (self.notes_deleted_by_steps.iter()).position(|held| held.id == *note)
            else {
                continue;
            };
            match stored {
                Some(stored) if Some(stored.notebook) == open && stored.deleted.is_some() => {
                    self.notes_deleted_by_steps[place].clone_from(&stored.summary);
                }
                Some(stored) if Some(stored.notebook) == open => {
                    self.notes_deleted_by_steps.remove(place);
                }
                _ => {
                    self.notes_deleted_by_steps.remove(place);
                    gone.push(*note);
                }
            }
        }
        gone
    }

    fn follow_remote_notes(&mut self, written: &RemoteChangeWritten) -> Option<Vec<NoteId>> {
        if let Some(notebooks) = &written.notebooks {
            self.notebooks.clone_from(notebooks);
        }
        let notebook = self.notebook.as_mut()?;
        if let Some(listed) = self
            .notebooks
            .iter()
            .find(|listed| listed.id == notebook.id)
        {
            notebook.name.clone_from(&listed.name);
        }
        for (note, stored) in &written.notes {
            let in_open = stored
                .as_ref()
                .filter(|stored| stored.notebook == notebook.id && stored.deleted.is_none());
            follow_note(&mut notebook.notes, *note, in_open, self.note_order);
            if let Some(deleted_notes) = self.deleted_notes.as_mut() {
                let deleted = stored
                    .as_ref()
                    .filter(|stored| stored.notebook == notebook.id);
                follow_deleted_note(deleted_notes, *note, deleted, self.wanted_note_order);
            }
        }
        Some(notebook.notes.iter().map(|summary| summary.id).collect())
    }

    fn apply_remote_blocks(&mut self, taken: &RemoteChangeTaken, notes: &[NoteId]) {
        let remove: Vec<BlockId> = self
            .loaded_blocks
            .iter()
            .filter(|loaded| {
                !notes.contains(&loaded.note) || taken.remove.contains(&loaded.block.id())
            })
            .map(|loaded| loaded.block.id())
            .collect();
        let mut remove = remove;
        let mut kept: Vec<NoteBlock> = self
            .loaded_blocks
            .iter()
            .filter(|loaded| !remove.contains(&loaded.block.id()))
            .cloned()
            .collect();
        let mut put = Vec::new();
        for note_block in &taken.put {
            if self.reaches_where_loaded(&mut kept, note_block, notes) {
                put.push(note_block.clone());
            } else if self.loaded_note_block(note_block.block.id()).is_some()
                && !remove.contains(&note_block.block.id())
            {
                remove.push(note_block.block.id());
            }
        }
        let Some(any_block) = put
            .first()
            .or_else(|| self.loaded_blocks.first())
            .map(|note_block| note_block.block.id())
        else {
            return;
        };
        let patch = Patch {
            put_notes: self.places_of_notes_put(&put, &remove, notes),
            put,
            remove,
            remove_notes: Vec::new(),
            selection: TextSelection::caret(TextPosition::start_of(any_block)),
        };
        notebook_editing::apply_patch(&mut self.loaded_blocks, &patch);
    }

    fn reaches_where_loaded(
        &self,
        loaded_after_puts: &mut Vec<NoteBlock>,
        put: &NoteBlock,
        notes: &[NoteId],
    ) -> bool {
        let in_place = loaded_after_puts.iter_mut().find(|loaded| {
            loaded.block.id() == put.block.id()
                && loaded.note == put.note
                && loaded.block.order_key() == put.block.order_key()
        });
        if let Some(in_place) = in_place {
            in_place.clone_from(put);
            return true;
        }
        loaded_after_puts.retain(|loaded| loaded.block.id() != put.block.id());
        let Some(note_place) = notes.iter().position(|note| *note == put.note) else {
            return false;
        };
        let notebook_place = |note_block: &NoteBlock| {
            notes
                .iter()
                .position(|note| *note == note_block.note)
                .map(|place| (place, note_block.block.order_key().clone()))
        };
        let wanted = (note_place, put.block.order_key().clone());
        let place = loaded_after_puts
            .iter()
            .position(|loaded| notebook_place(loaded).is_some_and(|loaded| loaded > wanted))
            .unwrap_or(loaded_after_puts.len());
        let reached = if loaded_after_puts.is_empty() {
            self.reaches_start && self.reaches_end
        } else if place == 0 {
            self.reaches_start
        } else if place == loaded_after_puts.len() {
            self.reaches_end
        } else {
            true
        };
        if reached {
            loaded_after_puts.insert(place, put.clone());
        }
        reached
    }

    fn places_of_notes_put(
        &self,
        put: &[NoteBlock],
        remove: &[BlockId],
        notes: &[NoteId],
    ) -> Vec<PutNote> {
        let loaded_notes: Vec<NoteId> = self
            .loaded_blocks
            .iter()
            .filter(|loaded| !remove.contains(&loaded.block.id()))
            .map(|loaded| loaded.note)
            .collect();
        let mut put_notes: Vec<PutNote> = Vec::new();
        for note_block in put {
            let note = note_block.note;
            if loaded_notes.contains(&note) || put_notes.iter().any(|put| put.note == note) {
                continue;
            }
            let Some(note_place) = notes.iter().position(|other| *other == note) else {
                continue;
            };
            let before = notes[..note_place]
                .iter()
                .rev()
                .find(|other| loaded_notes.contains(other));
            let after = notes[note_place + 1..]
                .iter()
                .find(|other| loaded_notes.contains(other));
            let place = match (before, after) {
                (Some(before), _) => NotePlace::After(*before),
                (None, Some(after)) => NotePlace::Before(*after),
                (None, None) => NotePlace::AtEnd,
            };
            put_notes.push(PutNote { note, place });
        }
        put_notes
    }
}

fn follow_note(
    notes: &mut Vec<notebook_store::NoteSummary>,
    note: NoteId,
    in_open: Option<&StoredNote>,
    note_order: notebook_model::NoteOrder,
) {
    let held = notes.iter().position(|summary| summary.id == note);
    match (held, in_open) {
        (Some(place), Some(stored)) => notes[place] = stored.summary.clone(),
        (Some(place), None) => {
            notes.remove(place);
        }
        (None, Some(stored)) => {
            let place = notes
                .iter()
                .position(|summary| {
                    note_order.compare(&summary.dates(), &stored.summary.dates())
                        == Ordering::Greater
                })
                .unwrap_or(notes.len());
            notes.insert(place, stored.summary.clone());
        }
        (None, None) => {}
    }
}

fn follow_deleted_note(
    deleted_notes: &mut Vec<DeletedNote>,
    note: NoteId,
    stored: Option<&StoredNote>,
    note_order: notebook_model::NoteOrder,
) {
    deleted_notes.retain(|deleted| deleted.summary.id != note);
    let Some((stored, deleted)) = stored.and_then(|stored| Some((stored, stored.deleted?))) else {
        return;
    };
    put_deleted_note_in_order(
        deleted_notes,
        DeletedNote {
            summary: stored.summary.clone(),
            deleted,
        },
        note_order,
    );
}
