use std::collections::HashMap;

use host_contract::{HostRequest, InputChanges, TextInputRequest};
use notebook_editing::{Edit, Patch, plan_edit};
use notebook_editor::{CaretMovement, TypedPiece, deletion, typing_formats};
use notebook_model::{BlockId, NoteId, Selection, Time};

use super::NotebookApp;
use crate::block_layouts::lay_out_loaded_blocks;
use crate::environment::text_layout_environment;

impl NotebookApp {
    /// Replaces the selection with `pieces` in turn: each text replaces the selection inside one block, and each
    /// line break deletes the selection inside one block and splits the block at the caret. Stops at a selection
    /// across blocks. Says whether anything changed.
    pub(super) fn type_pieces(&mut self, pieces: &[TypedPiece]) -> bool {
        let mut edited = false;
        for piece in pieces {
            let Some(selection) = self.selection else {
                break;
            };
            if selection.anchor.block != selection.head.block {
                break;
            }
            let applied = match piece {
                TypedPiece::Text(text) => self.replace_selection(selection, text),
                TypedPiece::LineBreak => {
                    if !selection.is_caret() {
                        self.replace_selection(selection, "");
                    }
                    self.split_at_caret()
                }
            };
            edited |= applied;
            if !applied {
                break;
            }
        }
        edited
    }

    /// Deletes towards `movement`, as Backspace and Delete do. Says whether anything changed.
    pub(super) fn delete_towards(&mut self, movement: CaretMovement) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let Some(kind) = self
            .loaded_block(selection.head.block)
            .map(notebook_model::Block::kind)
        else {
            return false;
        };
        self.with_caret_blocks(|blocks| deletion(blocks, selection, movement, kind))
            .flatten()
            .is_some_and(|edit| self.apply_edit(&edit))
    }

    /// Tells the host the app changed the text and the selection itself, when text input is started.
    pub(super) fn report_own_change(&mut self, text: bool) {
        self.follow_selection_with_input_text();
        if self.text_input_started {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(
                    InputChanges {
                        text,
                        selection: true,
                        geometry: false,
                    },
                )));
        }
    }

    pub(super) fn apply_edit(&mut self, edit: &Edit) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let Ok(planned) = plan_edit(edit, self.library.loaded_run(), selection) else {
            return false;
        };
        self.apply_patch(&planned.patch);
        true
    }

    fn replace_selection(&mut self, selection: Selection, text: &str) -> bool {
        let (start, end) = if selection.anchor.offset <= selection.head.offset {
            (selection.anchor, selection.head)
        } else {
            (selection.head, selection.anchor)
        };
        if selection.is_caret() && text.is_empty() {
            return true;
        }
        let Some(block) = self.loaded_block(start.block) else {
            return false;
        };
        let edit = Edit::ReplaceText {
            block: start.block,
            start: start.offset,
            end: end.offset,
            text: text.to_owned(),
            formats: typing_formats(block, start.offset),
        };
        self.apply_edit(&edit)
    }

    fn split_at_caret(&mut self) -> bool {
        let Some(caret) = self.selection.and_then(|selection| selection.caret_position()) else {
            return false;
        };
        let new_block = self.new_block_id();
        self.apply_edit(&Edit::SplitBlock {
            at: caret,
            new_block,
        })
    }

    fn new_block_id(&mut self) -> BlockId {
        let since_launch = i64::try_from(self.last_event_time.0.as_millis()).unwrap_or(i64::MAX);
        let time = Time::from_unix_millis(self.launch_time.unix_millis().saturating_add(since_launch));
        self.new_ids.block_id(time)
    }

    fn apply_patch(&mut self, patch: &Patch) {
        let mut height_changes: HashMap<NoteId, i64> = HashMap::new();
        let mut changed_blocks = patch.remove.clone();
        changed_blocks.extend(patch.put.iter().map(|put| put.block.id()));
        for block in &changed_blocks {
            let note = self.library.loaded_blocks().iter().find(|note_block| note_block.block.id() == *block);
            if let (Some(note_block), Some(layout)) = (note, self.layouts.remove(block)) {
                *height_changes.entry(note_block.note).or_default() -= i64::from(layout.height());
            }
        }
        self.library.apply(patch);
        if let Some(state) = self.host_state {
            lay_out_loaded_blocks(
                &mut self.fonts,
                &mut self.layouts,
                self.library.loaded_blocks(),
                text_layout_environment(state),
            );
        }
        for put in &patch.put {
            if let Some(layout) = self.layouts.get(&put.block.id()) {
                *height_changes.entry(put.note).or_default() += i64::from(layout.height());
            }
        }
        let notes = self.library.notebook().map(|notebook| notebook.notes.clone()).unwrap_or_default();
        if let Some(view) = self.view.as_mut() {
            for (note, height_change) in height_changes {
                if let Some(summary) = notes.iter().find(|summary| summary.id == note) {
                    view.change_note(note, summary.block_count, height_change);
                }
            }
        }
        self.selection = Some(patch.selection);
        self.caret_goal = None;
        self.bring_view_up_to_date();
    }

    pub(super) fn loaded_block(&self, block: BlockId) -> Option<&notebook_model::Block> {
        self.library
            .loaded_blocks()
            .iter()
            .find(|note_block| note_block.block.id() == block)
            .map(|note_block| &note_block.block)
    }
}
