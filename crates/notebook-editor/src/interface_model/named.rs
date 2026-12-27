use notebook_editing::{LoadedRun, StepJoining, UndoOrRedo};
use notebook_model::{
    BlockId, Formats, NoteBlock, Selection, SelectionEnd, TextPosition, TextSelection,
};

use notebook_settings::{CAPITALIZE_SENTENCES, CHECK_SPELLING, CORRECT_SPELLING};

use super::applying::Applying;
use super::setting_changes::toggle_setting;
use super::{
    Ask, ContentChange, HeadMove, InterfaceModel, LoadedNotebook, NamedActionReads, PasteStyle,
    ReadFirst, StepPatch, TextInputChange, ToolbarShowing, TypingFormat,
};
use crate::actions::{CaretMovement, NamedAction, NotebookEnd};
use crate::formatting::format_toggled;
use crate::kinds::{indent_edit, kind_edit, move_edit};
use crate::typing::deletion;

impl InterfaceModel {
    /// The reads applying `action` over `run` starts with, before it changes anything. The app makes the first
    /// before it ends a composition, which needs the selection's block, and waits for storage before the second.
    #[must_use]
    pub fn reads_before_named(&self, action: NamedAction, run: LoadedRun<'_>) -> NamedActionReads {
        NamedActionReads {
            selection_back: action.acts_on_selection() && !self.selection_is_loaded(run),
            beside_selection: self
                .text_selection()
                .filter(|_| reads_beside_selection(action)),
        }
    }

    fn read_before_named(
        &self,
        action: NamedAction,
        applying: &Applying<'_, impl LoadedNotebook>,
    ) -> Result<(), ReadFirst> {
        let reads = self.reads_before_named(action, applying.run());
        if reads.selection_back {
            applying.read(ReadFirst::Selection)?;
        }
        if let Some(selection) = reads.beside_selection {
            applying.read_beside(selection)?;
        }
        Ok(())
    }

    pub(super) fn apply_named(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        self.read_before_named(action, applying)?;
        if !action.keeps_typing_format() {
            self.typing_format = None;
        }
        match action {
            NamedAction::Move(movement) => {
                Ok(self.move_selection(movement, HeadMove::MakesCaret, applying))
            }
            NamedAction::Extend(movement) => {
                Ok(self.move_selection(movement, HeadMove::KeepsAnchor, applying))
            }
            NamedAction::MoveToNotebookEnd(end) => self.move_to_notebook_end(end, applying),
            NamedAction::MoveToNoteEnd(end) => {
                self.move_to_note_end(end, HeadMove::MakesCaret, applying)
            }
            NamedAction::ExtendToNoteEnd(end) => {
                self.move_to_note_end(end, HeadMove::KeepsAnchor, applying)
            }
            NamedAction::SelectAll => self.select_note(applying),
            NamedAction::SplitBlock => self.split_block(applying),
            NamedAction::Delete(movement) => self.delete(movement, applying),
            NamedAction::Cut | NamedAction::Copy => Ok(self.copy(action, applying)),
            NamedAction::CopyAsMarkdown => Ok(self.copy_as_markdown(applying)),
            NamedAction::Paste => Ok(self.ask_to_paste(PasteStyle::Copied, applying)),
            NamedAction::PasteAndMatchStyle => {
                Ok(self.ask_to_paste(PasteStyle::AtTheCaret, applying))
            }
            NamedAction::Undo => self.step_through_undo(UndoOrRedo::Undo, applying),
            NamedAction::Redo => self.step_through_undo(UndoOrRedo::Redo, applying),
            NamedAction::ToggleFormat(format) => Ok(self.toggle_format(format, applying)),
            NamedAction::SetKind(_)
            | NamedAction::ToggleListKind(_)
            | NamedAction::ToggleChecked
            | NamedAction::Indent
            | NamedAction::Outdent
            | NamedAction::MoveBlocks(_) => self.change_blocks(action, applying),
            NamedAction::NewNote => self.new_note(applying),
            NamedAction::Cancel => Ok(self
                .cancel_with_sidebars()
                .unwrap_or_else(|| self.hide_toolbar_on_cancel())),
            NamedAction::ChangeTextSize(change) => Ok(self.change_text_size(change, applying)),
            NamedAction::ToggleSettingsPane => Ok(self.toggle_settings_pane()),
            NamedAction::ToggleCheckSpelling => Ok(toggle_setting(&CHECK_SPELLING, applying)),
            NamedAction::ToggleCorrectSpelling => Ok(toggle_setting(&CORRECT_SPELLING, applying)),
            NamedAction::ToggleCapitalizeSentences => {
                Ok(toggle_setting(&CAPITALIZE_SENTENCES, applying))
            }
            NamedAction::ShowEditMenu => Ok(self.show_edit_menu(applying)),
            NamedAction::ToggleSidebar(_)
            | NamedAction::ToggleRelativeDates
            | NamedAction::SetNoteOrder(_)
            | NamedAction::StartSearch
            | NamedAction::ShowRecentlyDeleted
            | NamedAction::ShowNotes => Ok(self.apply_sidebar_action(action, applying)),
        }
    }

    fn show_edit_menu(&mut self, applying: &mut Applying<'_, impl LoadedNotebook>) -> bool {
        self.toolbar = ToolbarShowing::Hidden;
        applying.ask(Ask::ShowEditMenu);
        true
    }

    fn apply_sidebar_action(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        match action {
            NamedAction::StartSearch => return self.start_search(applying),
            NamedAction::ToggleSidebar(sidebar) => self.toggle_sidebar(sidebar),
            NamedAction::ToggleRelativeDates => self.dates_read = self.dates_read.toggled(),
            NamedAction::SetNoteOrder(note_order) => self.note_order = note_order,
            NamedAction::ShowRecentlyDeleted => {
                self.note_list_shows = super::NoteListShows::RecentlyDeleted;
                let _ = self.leave_search();
            }
            NamedAction::ShowNotes => self.note_list_shows = super::NoteListShows::Notes,
            _ => return false,
        }
        true
    }

    pub(super) fn apply_named_by_control(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if matches!(
            action,
            NamedAction::Cut
                | NamedAction::Copy
                | NamedAction::Paste
                | NamedAction::PasteAndMatchStyle
        ) {
            self.toolbar = ToolbarShowing::Hidden;
        }
        self.apply_named(action, applying)
    }

    pub(super) fn apply_named_by_key(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if action.moves_caret() {
            self.toolbar = ToolbarShowing::Hidden;
        }
        self.apply_named(action, applying)
    }

    fn hide_toolbar_on_cancel(&mut self) -> bool {
        let shown = self.toolbar == ToolbarShowing::Shown;
        self.toolbar = ToolbarShowing::Hidden;
        shown
    }

    fn move_selection(
        &mut self,
        movement: CaretMovement,
        head_move: HeadMove,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let Some(moved) = selection.moved(
            &applying.caret_blocks(),
            movement,
            head_move == HeadMove::KeepsAnchor,
        ) else {
            return false;
        };
        self.set_selection_with_caret_goal(Some(moved));
        applying.show_selection(moved.selection().text(), TextInputChange::Selection);
        true
    }

    fn move_to_notebook_end(
        &mut self,
        end: NotebookEnd,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if applying.notes().is_empty() {
            return Ok(false);
        }
        applying.read(match end {
            NotebookEnd::Start => ReadFirst::NotebookStart,
            NotebookEnd::End => ReadFirst::NotebookEnd,
        })?;
        let blocks = applying.run().blocks;
        let caret = match end {
            NotebookEnd::Start => blocks
                .first()
                .map(|first| TextPosition::start_of(first.block.id())),
            NotebookEnd::End => blocks.last().map(|last| TextPosition::end_of(&last.block)),
        };
        let Some(caret) = caret else {
            return Ok(false);
        };
        self.set_text_selection(TextSelection::caret(caret));
        applying.ask(Ask::JumpToNotebookEnd(end));
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        Ok(true)
    }

    fn select_note(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(head) = self.text_selection().map(|selection| selection.head) else {
            return Ok(false);
        };
        let Some(note) = applying.run().note_of(head.block) else {
            return Ok(false);
        };
        applying.read(ReadFirst::WholeNote(note))?;
        let run = applying.run();
        let (Some(first), Some(last)) =
            (run.blocks_of(note).next(), run.blocks_of(note).next_back())
        else {
            return Ok(false);
        };
        let first_block = first.block.id();
        let text = TextSelection {
            anchor: TextPosition::start_of(first_block),
            head: TextPosition::end_of(&last.block),
        };
        let mut selection = Selection::of_text(text);
        if !text.is_caret() && applying.note_date_words(note).is_some() {
            selection.anchor = SelectionEnd::NoteDateStart(first_block);
        }
        self.set_selection(selection);
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        Ok(true)
    }

    fn split_block(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.text_selection() else {
            return Ok(false);
        };
        applying.start_undo_step_with_next_edit();
        if !selection.is_caret() {
            self.type_over_selection(selection, "", StepJoining::Typing, applying)?;
        }
        if !self.split_at_caret(applying)? {
            return Ok(false);
        }
        if let Some(after) = self.text_selection() {
            applying.show_selection(after, TextInputChange::TextAndSelection);
        }
        Ok(true)
    }

    fn delete(
        &mut self,
        movement: CaretMovement,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.text_selection() else {
            return Ok(false);
        };
        if selection.anchor.block == selection.head.block {
            let edit = applying
                .run()
                .block(selection.head.block)
                .and_then(|note_block| {
                    deletion(
                        &applying.caret_blocks(),
                        selection,
                        movement,
                        note_block.block.kind(),
                    )
                });
            let Some(edit) = edit else {
                return Ok(movement == CaretMovement::LineStart);
            };
            let joining = if movement == CaretMovement::LineStart {
                StepJoining::Alone
            } else {
                StepJoining::Deleting
            };
            let Some(after) = applying.edit_reading_notes(&edit, selection, joining)? else {
                return Ok(false);
            };
            self.set_text_selection(after);
        } else if !self.type_over_selection(selection, "", StepJoining::Deleting, applying)? {
            return Ok(false);
        }
        if let Some(after) = self.text_selection() {
            applying.show_selection(after, TextInputChange::TextAndSelection);
        }
        Ok(true)
    }

    fn ask_to_paste(
        &self,
        style: PasteStyle,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        if self.selection.is_none() {
            return false;
        }
        applying.ask(Ask::ReadClipboard(style));
        true
    }

    fn step_through_undo(
        &mut self,
        undo_or_redo: UndoOrRedo,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let selection = match applying.step(undo_or_redo) {
            StepPatch::NoStep => return Ok(false),
            StepPatch::NotLoaded => {
                applying.read(match undo_or_redo {
                    UndoOrRedo::Undo => ReadFirst::UndoStep,
                    UndoOrRedo::Redo => ReadFirst::RedoStep,
                })?;
                return Ok(false);
            }
            StepPatch::Ready(patch) => patch.selection,
            StepPatch::NoteDeletion(selection) => selection,
        };
        applying.change(match undo_or_redo {
            UndoOrRedo::Undo => ContentChange::Undo,
            UndoOrRedo::Redo => ContentChange::Redo,
        });
        self.set_text_selection(selection);
        applying.show_selection(selection, TextInputChange::TextAndSelection);
        Ok(true)
    }

    fn toggle_format(
        &mut self,
        format: Formats,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(selection) = self.text_selection() else {
            return false;
        };
        if let Some(caret) = selection.caret_position() {
            let Some(block) = applying.run().block(caret.block) else {
                return false;
            };
            let formats = self.typing_formats_at(selection, &block.block, caret.text_offset);
            let toggled = if formats.contains(format) {
                formats.without(format)
            } else {
                formats.with(format)
            };
            self.typing_format = Some(TypingFormat {
                caret: selection,
                formats: toggled,
            });
            return true;
        }
        let Some(after) = format_toggled(applying.run().blocks, selection, format)
            .and_then(|edit| applying.edit(&edit, selection, StepJoining::Alone))
        else {
            return false;
        };
        self.set_selection_after_edit(after, applying);
        applying.show_selection(after, TextInputChange::TextAndSelection);
        true
    }

    fn change_blocks(
        &mut self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(selection) = self.text_selection() else {
            return Ok(false);
        };
        let touched = blocks_touched_by(applying.run(), selection);
        let edit = kind_edit(action, &touched)
            .or_else(|| indent_edit(action, &touched))
            .or_else(|| move_edit(action, &touched));
        let Some(edit) = edit else {
            return Ok(true);
        };
        if let Some(after) = applying.edit_reading_notes(&edit, selection, StepJoining::Alone)? {
            self.set_selection_after_edit(after, applying);
            applying.show_selection(after, TextInputChange::TextAndSelection);
        }
        Ok(true)
    }
}

fn blocks_touched_by(run: LoadedRun<'_>, selection: TextSelection) -> Vec<NoteBlock> {
    let place = |block: BlockId| NoteBlock::place_in(run.blocks, block);
    match (place(selection.anchor.block), place(selection.head.block)) {
        (Some(anchor), Some(head)) => run.blocks[anchor.min(head)..=anchor.max(head)].to_vec(),
        _ => Vec::new(),
    }
}

pub(super) const fn reads_beside_selection(action: NamedAction) -> bool {
    matches!(
        action,
        NamedAction::Move(_)
            | NamedAction::Extend(_)
            | NamedAction::SplitBlock
            | NamedAction::Delete(_)
            | NamedAction::SetKind(_)
            | NamedAction::ToggleListKind(_)
            | NamedAction::ToggleChecked
            | NamedAction::Indent
            | NamedAction::Outdent
            | NamedAction::MoveBlocks(_)
    )
}
