use notebook_model::{Selection, SelectionEnd, TextPosition, TextSelection};

use super::applying::Applying;
use super::{Action, Ask, InterfaceModel, LoadedNotebook, TextInputChange};
use crate::actions::NamedAction;

impl InterfaceModel {
    pub(super) const fn set_text_selection(&mut self, selection: TextSelection) {
        self.set_selection(Selection::of_text(selection));
    }

    pub(super) fn keep_selection_at(&mut self, kept: impl Fn(TextPosition) -> TextPosition) {
        let end_kept = |end: SelectionEnd| match end {
            SelectionEnd::NoteDateStart(_) => end,
            SelectionEnd::Text(position) => SelectionEnd::Text(kept(position)),
        };
        self.selection = self.selection.map(|held| {
            let Selection { anchor, head } = held.selection();
            held.kept_at(Selection {
                anchor: end_kept(anchor),
                head: end_kept(head),
            })
        });
    }

    pub(super) fn set_selection_after_edit(
        &mut self,
        after: TextSelection,
        applying: &Applying<'_, impl LoadedNotebook>,
    ) {
        let run = applying.run();
        let end_after = |before: SelectionEnd, text: TextPosition| {
            let begins_its_note = run
                .first_block_beside(text.block)
                .is_some_and(|first_block| text.is_at(TextPosition::start_of(first_block)));
            if before.is_note_date_start() && begins_its_note {
                SelectionEnd::NoteDateStart(text.block)
            } else {
                SelectionEnd::Text(text)
            }
        };
        let selection = self.selection().map_or_else(
            || Selection::of_text(after),
            |before| {
                let note_date = run
                    .first_block_beside(after.head.block)
                    .filter(|_| before.holds_a_note_date_alone())
                    .map(|first_block| before.with_note_date_above(first_block));
                note_date.unwrap_or_else(|| Selection {
                    anchor: end_after(before.anchor, after.anchor),
                    head: end_after(before.head, after.head),
                })
            },
        );
        self.set_selection(selection);
    }

    pub(super) fn move_note_date_ends(
        &mut self,
        selection: Selection,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        self.set_selection(selection);
        self.typing_format = None;
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        true
    }

    pub(super) fn refuses_an_edit_of_a_note_date_alone(
        &self,
        action: &Action,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let refuses = action.changes_selected_text()
            && self
                .selection()
                .is_some_and(|selection| selection.holds_a_note_date_alone());
        if refuses && action.comes_from_text_input() {
            applying.ask(Ask::TellTextInputAfterTyping);
        }
        refuses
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

impl Action {
    const fn changes_selected_text(&self) -> bool {
        match self {
            Self::Type { .. }
            | Self::Compose { .. }
            | Self::PasteArrived(_)
            | Self::CutWritten(_) => true,
            Self::Named(named) | Self::NamedByKey(named) => named.changes_selected_text(),
            Self::EndComposing
            | Self::FinishComposing
            | Self::SelectFromPlatform(_)
            | Self::PlaceCaretAtLaunch(_)
            | Self::FocusWindow(_)
            | Self::ShowToolbar
            | Self::HideToolbar
            | Self::Press { .. }
            | Self::SelectMisspelledWord(_)
            | Self::MakeReplacements { .. }
            | Self::ReleasePress { .. }
            | Self::DragSelection(_)
            | Self::MoveNoteDateEnds(_)
            | Self::ToggleCheckedAt(_)
            | Self::LiftListItem(_)
            | Self::DropListItem { .. }
            | Self::PutBackListItem
            | Self::EditMenuWanted { .. }
            | Self::StartPlatformSelectionDrag
            | Self::EndPlatformSelectionDrag
            | Self::StartKeyboardCaretFloat
            | Self::EndKeyboardCaretFloat
            | Self::EndSelection
            | Self::ShowChrome
            | Self::RestChrome
            | Self::KeepSidebarInFull(_)
            | Self::GoToNote(_)
            | Self::GoFromNoteTakenOut(_)
            | Self::SwitchNotebook(_)
            | Self::FocusNotebookView(_)
            | Self::SettleSidebars(_)
            | Self::Search(_)
            | Self::LeaveSearch
            | Self::OpenSearchHit(_)
            | Self::SetWrittenDay { .. }
            | Self::CloseSettingsPane
            | Self::EditCustomNoteDateFormat(_)
            | Self::SetSetting { .. }
            | Self::ResetAppearance => false,
        }
    }
}

impl NamedAction {
    const fn changes_selected_text(self) -> bool {
        match self {
            Self::SplitBlock
            | Self::Delete(_)
            | Self::Cut
            | Self::Paste
            | Self::PasteAndMatchStyle
            | Self::ToggleFormat(_)
            | Self::SetKind(_)
            | Self::ToggleListKind(_)
            | Self::ToggleChecked
            | Self::Indent
            | Self::Outdent
            | Self::MoveBlocks(_) => true,
            Self::Move(_)
            | Self::Extend(_)
            | Self::MoveToNotebookEnd(_)
            | Self::MoveToNoteEnd(_)
            | Self::ExtendToNoteEnd(_)
            | Self::SelectAll
            | Self::Copy
            | Self::CopyAsMarkdown
            | Self::Undo
            | Self::Redo
            | Self::NewNote
            | Self::Cancel
            | Self::ChangeTextSize(_)
            | Self::ShowEditMenu
            | Self::ToggleSidebar(_)
            | Self::ToggleRelativeDates
            | Self::SetNoteOrder(_)
            | Self::StartSearch
            | Self::ShowRecentlyDeleted
            | Self::ShowNotes
            | Self::ToggleSettingsPane
            | Self::ToggleCheckSpelling
            | Self::ToggleCorrectSpelling
            | Self::ToggleCapitalizeSentences => false,
        }
    }
}
