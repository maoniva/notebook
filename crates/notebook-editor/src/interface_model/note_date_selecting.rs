use notebook_editing::CopiedNoteDate;
use notebook_model::{BlockId, NoteBlock, Selection, SelectionEnd, TextSelection};

use super::applying::Applying;
use super::{Action, Ask, InterfaceModel, LoadedNotebook};
use crate::actions::NamedAction;

impl InterfaceModel {
    pub(super) const fn set_text_selection(&mut self, selection: TextSelection) {
        self.set_selection(Selection::of_text(selection));
    }

    pub(super) fn leaves_a_note_date_alone(
        &self,
        action: &Action,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let leaves = action.changes_selected_text()
            && self
                .selection()
                .is_some_and(|selection| selection.holds_a_note_date_alone());
        if leaves && action.comes_from_text_input() {
            applying.ask(Ask::TellTextInputAfterTyping);
        }
        leaves
    }

    pub(super) fn let_go_of_note_dates_not_shown(
        &mut self,
        applying: &Applying<'_, impl LoadedNotebook>,
    ) {
        let Some(selection) = self.selection() else {
            return;
        };
        let run = applying.run();
        let shown = |end: SelectionEnd| {
            let note = run.note_of(end.text_position().block);
            if note.is_some_and(|note| applying.note_date_words(note).is_none()) {
                SelectionEnd::Text(end.text_position())
            } else {
                end
            }
        };
        if selection.anchor.is_note_date_start() || selection.head.is_note_date_start() {
            self.set_selection(Selection {
                anchor: shown(selection.anchor),
                head: shown(selection.head),
            });
        }
    }
}

pub(super) fn note_dates_copied(
    selection: Selection,
    applying: &Applying<'_, impl LoadedNotebook>,
) -> Vec<CopiedNoteDate> {
    let blocks = applying.run().blocks;
    let place = |block: BlockId| NoteBlock::place_in(blocks, block);
    let (start, end) = selection.in_order(place);
    let (Some(first), Some(last)) = (
        place(start.text_position().block),
        place(end.text_position().block),
    ) else {
        return Vec::new();
    };
    blocks[first..=last]
        .chunk_by(|one, other| one.note == other.note)
        .map(|blocks_of_note| &blocks_of_note[0])
        .filter(|first_block| selection.holds_note_date_above(first_block.block.id(), place))
        .filter_map(|first_block| {
            Some(CopiedNoteDate {
                note: first_block.note,
                words: applying.note_date_words(first_block.note)?,
            })
        })
        .collect()
}

impl Action {
    pub(super) const fn changes_selected_text(&self) -> bool {
        match self {
            Self::Type { .. }
            | Self::Compose { .. }
            | Self::PasteArrived(_)
            | Self::CutWritten(_) => true,
            Self::Named(named) | Self::NamedByKey(named) => matches!(
                named,
                NamedAction::SplitBlock
                    | NamedAction::Delete(_)
                    | NamedAction::Cut
                    | NamedAction::Paste
                    | NamedAction::PasteAndMatchStyle
                    | NamedAction::ToggleFormat(_)
                    | NamedAction::SetKind(_)
                    | NamedAction::ToggleListKind(_)
                    | NamedAction::ToggleChecked
                    | NamedAction::Indent
                    | NamedAction::Outdent
                    | NamedAction::MoveBlocks(_)
            ),
            _ => false,
        }
    }
}
