use notebook_editing::{
    Edit, LoadedRun, PlannedEdit, Refusal, StepJoining, UndoOrRedo, apply_patch, plan_edit,
};
use notebook_model::{
    Block, BlockId, ListNumbering, NoteBlock, NoteId, TextPosition, TextSelection,
};
use notebook_settings::{SettingChange, Settings};

use super::TextInputChange;
use super::{Applied, Ask, ContentChange, LoadedNotebook, NoteBlockCount, ReadFirst, StepPatch};
use crate::caret_movement::CaretBlock;

/// An action being applied over a notebook: the changes and the asks it has made so far, and a copy of the loaded
/// blocks as its edits leave them once it makes a second edit.
pub struct Applying<'n, N> {
    notebook: &'n mut N,
    changes: Vec<ContentChange>,
    setting_changes: Vec<SettingChange>,
    asks: Vec<Ask>,
    edited_blocks: Option<Vec<NoteBlock>>,
    next_edit_starts_a_step: bool,
    next_edit_undoes_to: Option<TextSelection>,
}

impl<'n, N: LoadedNotebook> Applying<'n, N> {
    pub const fn new(notebook: &'n mut N) -> Self {
        Self {
            notebook,
            changes: Vec::new(),
            setting_changes: Vec::new(),
            asks: Vec::new(),
            edited_blocks: None,
            next_edit_starts_a_step: false,
            next_edit_undoes_to: None,
        }
    }

    pub fn finish(self, taken: bool) -> Applied {
        Applied {
            taken,
            changes: self.changes,
            setting_changes: self.setting_changes,
            asks: self.asks,
        }
    }

    /// The settings the open library holds, once it holds them.
    pub fn settings(&self) -> Option<&Settings> {
        self.notebook.settings()
    }

    /// Gives back a change to the settings, for the app to make; it is never an undo step.
    pub fn change_setting(&mut self, change: SettingChange) {
        self.setting_changes.push(change);
    }

    /// Asks for `read` first, unless it was made.
    pub fn read(&self, read: ReadFirst) -> Result<(), ReadFirst> {
        if self.notebook.reads_made().contains(&read) {
            Ok(())
        } else {
            Err(read)
        }
    }

    /// Asks for a screen of blocks past the loaded ones beside the selection head and then its anchor, where either
    /// is in the first or the last loaded block and the loaded blocks do not reach that end of the notebook.
    pub fn read_beside(&self, selection: TextSelection) -> Result<(), ReadFirst> {
        self.read_beside_text_positions(&[selection.head, selection.anchor])
    }

    /// Asks for a screen of blocks past the loaded ones beside each of `text_positions` in turn, as
    /// [`Applying::read_beside`] does.
    pub fn read_beside_text_positions(
        &self,
        text_positions: &[TextPosition],
    ) -> Result<(), ReadFirst> {
        for &text_position in text_positions {
            if self.needs_blocks_beside(text_position) {
                self.read(ReadFirst::BlocksBeside(text_position))?;
            }
        }
        Ok(())
    }

    fn needs_blocks_beside(&self, text_position: TextPosition) -> bool {
        let run = self.notebook.run();
        let is = |note_block: Option<&NoteBlock>| {
            note_block.is_some_and(|note_block| note_block.block.id() == text_position.block)
        };
        (is(run.blocks.first()) && !run.reaches_start)
            || (is(run.blocks.last()) && !run.reaches_end)
    }

    /// The loaded blocks as the edits made so far leave them.
    pub fn run(&self) -> LoadedRun<'_> {
        let run = self.notebook.run();
        self.edited_blocks
            .as_deref()
            .map_or(run, |blocks| LoadedRun { blocks, ..run })
    }

    /// The list numbering in force before the first loaded block.
    pub fn list_numbering_before_run(&self) -> ListNumbering {
        self.notebook.list_numbering_before_run()
    }

    /// The changes made so far.
    pub fn changes(&self) -> &[ContentChange] {
        &self.changes
    }

    /// The block as the last edit recorded as an undo step so far put it, or `None` when that edit did not put it.
    pub fn block_last_put(&self, block: BlockId) -> Option<&Block> {
        let planned = self.changes.iter().rev().find_map(|change| match change {
            ContentChange::Edit { planned, .. } => Some(planned),
            _ => None,
        })?;
        let mut put = planned.patch.put.iter();
        put.find(|note_block| note_block.block.id() == block)
            .map(|note_block| &note_block.block)
    }

    pub fn caret_blocks(&self) -> Vec<CaretBlock<'_>> {
        self.notebook.caret_blocks()
    }

    pub fn notes(&self) -> &[NoteBlockCount] {
        self.notebook.notes()
    }

    /// Whether every block of `note` is loaded.
    pub fn note_is_loaded_whole(&self, note: NoteId) -> bool {
        let loaded = u64::try_from(self.run().blocks_of(note).count()).unwrap_or(u64::MAX);
        (self.notes().iter()).any(|held| held.note == note && held.block_count == loaded)
    }

    /// Whether `note` is a blank note that never held anything but whitespace.
    pub fn note_is_untouched(&self, note: NoteId) -> bool {
        self.notebook.note_is_untouched(note)
    }

    /// Whether `note` goes when the person leaves it: it is untouched, and no edit changed it together with another.
    pub fn note_goes_when_left(&self, note: NoteId) -> bool {
        self.notebook.note_goes_when_left(note)
    }

    pub fn step(&self, undo_or_redo: UndoOrRedo) -> StepPatch<'_> {
        match undo_or_redo {
            UndoOrRedo::Undo => self.notebook.step_to_undo(),
            UndoOrRedo::Redo => self.notebook.step_to_redo(),
        }
    }

    /// The words of the note date shown above `note`, or `None` when none shows.
    pub fn note_date_words(&self, note: NoteId) -> Option<String> {
        self.notebook.note_date_words(note)
    }

    /// An id for a block the action makes.
    pub fn new_block_id(&mut self) -> BlockId {
        self.notebook.new_block_id()
    }

    /// An id for a note the action makes.
    pub fn new_note_id(&mut self) -> NoteId {
        self.notebook.new_note_id()
    }

    /// Plans `edit` over the blocks as the edits made so far leave them, with `selection` the selection before it.
    pub fn plan(&mut self, edit: &Edit, selection: TextSelection) -> Option<PlannedEdit> {
        self.copy_blocks_once_edited();
        plan_edit(edit, self.run(), selection).ok()
    }

    fn make_edit(&mut self, mut planned: PlannedEdit, joining: StepJoining) -> TextSelection {
        if planned.changes_nothing() {
            return planned.patch.selection;
        }
        if let Some(before) = self.next_edit_undoes_to.take() {
            planned.inverse.selection = before;
        }
        if let Some(blocks) = self.edited_blocks.as_mut() {
            apply_patch(blocks, &planned.patch);
        }
        let selection = planned.patch.selection;
        if std::mem::take(&mut self.next_edit_starts_a_step) {
            self.changes.push(ContentChange::EndUndoStep);
        }
        self.changes.push(ContentChange::Edit { planned, joining });
        selection
    }

    /// Plans `edit` and records it as an undo step joined as `joining` allows, giving back the selection after it,
    /// or `None` when it cannot be planned.
    pub fn edit(
        &mut self,
        edit: &Edit,
        selection: TextSelection,
        joining: StepJoining,
    ) -> Option<TextSelection> {
        let planned = self.plan(edit, selection)?;
        Some(self.make_edit(planned, joining))
    }

    /// Plans `edit` and records it as `edit` does, asking first for the rest of the notes `selection` is in when
    /// the edit needs blocks of them that are not loaded.
    pub fn edit_reading_notes(
        &mut self,
        edit: &Edit,
        selection: TextSelection,
        joining: StepJoining,
    ) -> Result<Option<TextSelection>, ReadFirst> {
        self.copy_blocks_once_edited();
        match plan_edit(edit, self.run(), selection) {
            Ok(planned) => Ok(Some(self.make_edit(planned, joining))),
            Err(Refusal::NeighbourNotLoaded) => {
                self.read(ReadFirst::RestOfNotes(selection))?;
                Ok(None)
            }
            Err(_) => Ok(None),
        }
    }

    /// Leaves the selection at `selection` once the last edit made so far is made, or made again by Redo.
    pub fn leave_last_edit_at(&mut self, selection: TextSelection) {
        let last = self
            .changes
            .iter_mut()
            .rev()
            .find_map(|change| match change {
                ContentChange::Edit { planned, .. } => Some(planned),
                _ => None,
            });
        if let Some(planned) = last {
            planned.patch.selection = selection;
        }
    }

    /// Ends the open undo step before the next edit, if the action makes one.
    pub const fn start_undo_step_with_next_edit(&mut self) {
        self.next_edit_starts_a_step = true;
    }

    /// Makes `edits`, and has the undo of the first of them that changes something put `selection` back, in place of
    /// the one it is planned over.
    pub fn undoing_first_edit_to<T>(
        &mut self,
        selection: Option<TextSelection>,
        edits: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.next_edit_undoes_to = selection;
        let made = edits(self);
        self.next_edit_undoes_to = None;
        made
    }

    /// Makes `edit`, and joins its undo step to the one before it when it `finishes_deletion` and made an edit that
    /// changes something.
    pub fn finishing_deletion<T>(
        &mut self,
        finishes_deletion: bool,
        edit: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let edits_before = self.edits_made();
        let made = edit(self);
        if finishes_deletion && self.edits_made() > edits_before {
            self.change(ContentChange::JoinLatestUndoSteps);
        }
        made
    }

    fn edits_made(&self) -> usize {
        self.changes
            .iter()
            .filter(|change| matches!(change, ContentChange::Edit { .. }))
            .count()
    }

    pub fn change(&mut self, change: ContentChange) {
        self.changes.push(change);
    }

    pub fn ask(&mut self, ask: Ask) {
        self.asks.push(ask);
    }

    /// Asks to reveal `selection`'s head and to tell the platform's text input of the change, of the text too when
    /// `text` is true.
    pub fn show_selection(&mut self, selection: TextSelection, change: TextInputChange) {
        self.ask(Ask::Reveal(selection.head));
        self.ask(Ask::TellTextInput(change));
    }

    /// Copies the loaded blocks and applies the edits made so far to the copy, once, so that [`Applying::run`] gives
    /// them as the edits leave them.
    pub fn copy_blocks_once_edited(&mut self) {
        if self.edited_blocks.is_some() {
            return;
        }
        let patches: Vec<_> = self
            .changes
            .iter()
            .filter_map(|change| match change {
                ContentChange::Edit { planned, .. } => Some(&planned.patch),
                _ => None,
            })
            .collect();
        if patches.is_empty() {
            return;
        }
        let mut blocks = self.notebook.run().blocks.to_vec();
        for patch in patches {
            apply_patch(&mut blocks, patch);
        }
        self.edited_blocks = Some(blocks);
    }
}
