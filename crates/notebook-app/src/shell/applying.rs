use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use host_contract::{EventOutcome, HostRequest, HostTime, ScrollerMove, ServiceRequest};
use notebook_drawing::BlockLayout;
use notebook_editing::{LoadedRun, UndoOrRedo};
use notebook_editor::{
    Action, Applied, Ask, CaretBlock, ContentChange, InterfaceModel, LoadedNotebook, NamedAction,
    NoteBlockCount, NotebookEnd, ReadFirst, StepPatch, TextInputChange, ToolbarShowing,
};
use notebook_library::OpenLibrary;
use notebook_model::{BlockId, ListNumbering, NoteId, TextSelection, Time};
use notebook_settings::Settings;
use notebook_store::NotePart;
use notebook_view::ViewportAnchor;

use super::NotebookShell;
use super::note_dates::NoteDateWording;
use crate::new_ids::NewIds;

struct AppNotebook<'a> {
    library: &'a OpenLibrary,
    layouts: &'a HashMap<BlockId, BlockLayout>,
    text_left: Option<f32>,
    note_date_wording: Option<NoteDateWording<'a>>,
    notes: OnceCell<Vec<NoteBlockCount>>,
    reads_made: &'a [ReadFirst],
    new_ids: &'a mut NewIds,
    made_at: Time,
}

impl LoadedNotebook for AppNotebook<'_> {
    fn run(&self) -> LoadedRun<'_> {
        self.library.loaded_run()
    }

    fn list_numbering_before_run(&self) -> ListNumbering {
        self.library.list_numbering_before_loaded().clone()
    }

    fn caret_blocks(&self) -> Vec<CaretBlock<'_>> {
        self.text_left.map_or_else(Vec::new, |text_left| {
            caret_blocks(self.library, self.layouts, text_left)
        })
    }

    fn notes(&self) -> &[NoteBlockCount] {
        self.notes.get_or_init(|| {
            self.library
                .notebook()
                .map(|notebook| {
                    notebook
                        .notes
                        .iter()
                        .map(|summary| NoteBlockCount {
                            note: summary.id,
                            block_count: summary.block_count,
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    fn note_is_untouched(&self, note: NoteId) -> bool {
        self.library.note_is_untouched(note)
    }

    fn note_goes_when_left(&self, note: NoteId) -> bool {
        self.library.note_goes_when_left(note)
    }

    fn step_to_undo(&self) -> StepPatch<'_> {
        step_patch(self.library, UndoOrRedo::Undo)
    }

    fn step_to_redo(&self) -> StepPatch<'_> {
        step_patch(self.library, UndoOrRedo::Redo)
    }

    fn reads_made(&self) -> &[ReadFirst] {
        self.reads_made
    }

    fn settings(&self) -> Option<&Settings> {
        self.library.settings()
    }

    fn note_date_words(&self, note: NoteId) -> Option<String> {
        let notes = &self.library.notebook()?.notes;
        let summary = notes.iter().find(|summary| summary.id == note)?;
        self.note_date_wording?.words(summary)
    }

    fn new_block_id(&mut self) -> BlockId {
        self.new_ids.block_id(self.made_at)
    }

    fn new_note_id(&mut self) -> NoteId {
        self.new_ids.note_id(self.made_at)
    }
}

pub(super) fn caret_blocks<'a>(
    library: &'a OpenLibrary,
    layouts: &'a HashMap<BlockId, BlockLayout>,
    text_left: f32,
) -> Vec<CaretBlock<'a>> {
    library
        .loaded_blocks()
        .iter()
        .filter_map(|note_block| {
            let block = note_block.block.id();
            let layout = layouts.get(&block)?;
            Some(CaretBlock {
                block,
                text: note_block.block.text(),
                layout: layout.paragraph(),
                paragraph_left: text_left + f32::from(layout.text_left()),
            })
        })
        .collect()
}

fn step_patch(library: &OpenLibrary, undo_or_redo: UndoOrRedo) -> StepPatch<'_> {
    let (has_step, patch) = match undo_or_redo {
        UndoOrRedo::Undo => (library.has_step_to_undo(), library.patch_to_undo()),
        UndoOrRedo::Redo => (library.has_step_to_redo(), library.patch_to_redo()),
    };
    let deletes_note = library.note_deletion_for(undo_or_redo).is_some();
    match (has_step, patch) {
        (_, Some(patch)) if deletes_note => StepPatch::NoteDeletion(patch.selection),
        (_, Some(patch)) => StepPatch::Ready(patch),
        (true, None) => StepPatch::NotLoaded,
        (false, None) => StepPatch::NoStep,
    }
}

#[derive(Debug)]
pub(super) struct Watched {
    pub(super) action: Action,
    pub(super) model: InterfaceModel,
    note_of_selection: Option<NoteId>,
    place_to_keep: Option<ViewportAnchor>,
}

impl NotebookShell {
    pub(super) fn apply_action(&mut self, action: Action, time: HostTime) -> EventOutcome {
        self.apply_action_after(action, Vec::new(), time)
    }

    pub(super) fn apply_action_after(
        &mut self,
        action: Action,
        mut reads_made: Vec<ReadFirst>,
        time: HostTime,
    ) -> EventOutcome {
        let before = Watched {
            place_to_keep: action
                .may_change_settings()
                .then(|| self.place_to_keep())
                .flatten(),
            action,
            note_of_selection: self.note_of_selection(),
            model: self.model.clone(),
        };
        loop {
            match self.apply_over_loaded_notebook(before.action.clone(), &reads_made) {
                Err(read) => {
                    self.read_first(read);
                    reads_made.push(read);
                }
                Ok(applied) => return self.carry_out(applied, &before, time),
            }
        }
    }

    fn apply_over_loaded_notebook(
        &mut self,
        action: Action,
        reads_made: &[ReadFirst],
    ) -> Result<Applied, ReadFirst> {
        let text_left = self
            .host_state
            .as_ref()
            .map(|state| geometry::pixels_from_whole(self.picture(state).text_left));
        let made_at = self.wall_time(self.last_event_time);
        let mut notebook = AppNotebook {
            library: &self.library,
            layouts: &self.layouts,
            text_left,
            note_date_wording: NoteDateWording::of(&self.sidebars, &self.settings),
            notes: OnceCell::new(),
            reads_made,
            new_ids: &mut self.new_ids,
            made_at,
        };
        self.model.apply(action, &mut notebook)
    }

    fn read_first(&mut self, read: ReadFirst) {
        match read {
            ReadFirst::Selection => {
                if self.read_selection_back() {
                    self.report_own_change(false);
                }
            }
            ReadFirst::BlocksBeside(position) => self.load_blocks_beside(position),
            ReadFirst::NotebookStart | ReadFirst::NotebookEnd => self.read_notebook_end(read),
            ReadFirst::WholeNote(note) => self.take_in_note(note, NotePart::Whole),
            ReadFirst::NoteStart(note) => {
                let count = self.blocks_per_screen();
                self.take_in_note(note, NotePart::First(count));
                self.bring_view_up_to_date();
            }
            ReadFirst::AroundBlock(block) => self.read_around_search_hit(block),
            ReadFirst::RestOfNotes(selection) => self.read_rest_of_notes(selection),
            ReadFirst::Notebook(notebook) => self.read_other_notebook(notebook),
            ReadFirst::UndoStep => {
                if self.library.read_to_undo() {
                    self.take_in_read_note();
                    while self.library.read_on_to_undo() {
                        self.wait_for_storage();
                    }
                }
            }
            ReadFirst::RedoStep => {
                if self.library.read_to_redo() {
                    self.take_in_read_note();
                    while self.library.read_on_to_redo() {
                        self.wait_for_storage();
                    }
                }
            }
        }
    }

    fn read_rest_of_notes(&mut self, selection: TextSelection) {
        self.wait_for_storage();
        let notes: Vec<NoteId> = [selection.anchor.block, selection.head.block]
            .iter()
            .filter_map(|block| self.library.loaded_note_block(*block))
            .map(|note_block| note_block.note)
            .collect();
        let read = self.library.read_rest_of_notes(&notes);
        if !read.is_empty() {
            self.wait_for_storage();
            self.library
                .let_go_beyond_rest_of_notes(&notes, &read, &self.blocks_kept_loaded());
            self.let_go_of_layouts_not_loaded();
        }
    }

    fn read_notebook_end(&mut self, read: ReadFirst) {
        let Some(notes) = self.library.notebook().map(|notebook| &notebook.notes) else {
            return;
        };
        let count = self.blocks_per_screen();
        let (note, part) = if read == ReadFirst::NotebookStart {
            (notes.first(), NotePart::First(count))
        } else {
            (notes.last(), NotePart::Last(count))
        };
        if let Some(note) = note.map(|note| note.id) {
            self.take_in_note(note, part);
        }
    }

    pub(super) fn take_in_read_note(&mut self) {
        self.far_read_place = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
        self.bring_view_up_to_date();
    }

    pub(super) fn read_where_no_block_is_loaded(&mut self, note: Option<NoteId>) {
        if self.library.loaded_blocks().is_empty()
            && let Some(note) = note
        {
            self.take_in_note(note, NotePart::First(self.blocks_per_screen()));
        }
    }

    pub(super) fn take_in_note(&mut self, note: NoteId, part: NotePart) {
        self.library.load_note(note, part);
        self.far_read_place = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
    }

    fn carry_out(&mut self, applied: Applied, before: &Watched, time: HostTime) -> EventOutcome {
        let put: HashSet<BlockId> = applied
            .changes
            .iter()
            .filter_map(|change| match change {
                ContentChange::Edit { planned, .. } => {
                    Some(planned.patch.put.iter().map(|put| put.block.id()))
                }
                _ => None,
            })
            .flatten()
            .collect();
        self.let_go_of_found_word_edited(&put);
        let asked_anything = !applied.changes.is_empty() || !applied.asks.is_empty();
        let reveals = applied.asks.iter().any(|ask| matches!(ask, Ask::Reveal(_)));
        for change in applied.changes {
            self.make_change(change, before, time);
        }
        if self.model.settings_pane_open() != before.model.settings_pane_open() {
            self.forget_settings_pane_after_slide();
        }
        self.change_settings(applied.setting_changes, before.place_to_keep, time);
        self.follow_composition(before.model.composition(), &put);
        self.follow_typed_text(before);
        if before.model.text_selection().is_some() {
            self.go_to_note_of_selection_moved_from(before.note_of_selection);
        }
        self.follow_model(before, time);
        if before.action.comes_from_text_input() {
            self.follow_text_input(before, reveals, time);
            if asked_anything || self.model != before.model {
                self.requests.push(HostRequest::Frame);
            }
        }
        for ask in applied.asks {
            self.carry_out_ask(ask, time);
        }
        if applied.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn make_change(&mut self, change: ContentChange, before: &Watched, time: HostTime) {
        match change {
            ContentChange::Edit { planned, joining } => {
                let patch = planned.patch.clone();
                let note_before = self.note_of_block(planned.inverse.selection.head.block);
                self.apply_with_layout(&patch, |library, time| {
                    library.apply_edit(planned, joining, note_before, time);
                });
            }
            ContentChange::RemoveUntouchedNote(planned) => {
                let caret_stayed = |note: &NoteId| self.selection_touches(*note);
                if planned.patch.remove_notes.iter().any(caret_stayed) {
                    return;
                }
                self.apply_with_layout(&planned.patch, |library, time| {
                    library.remove_untouched_note(&planned, time);
                });
            }
            ContentChange::EndUndoStep => self.library.end_undo_step(),
            ContentChange::JoinLatestUndoSteps => self.library.join_latest_undo_steps(),
            ContentChange::Undo => {
                self.undo_or_redo(UndoOrRedo::Undo, before.model.text_selection(), time);
            }
            ContentChange::Redo => {
                self.undo_or_redo(UndoOrRedo::Redo, before.model.text_selection(), time);
            }
            ContentChange::SetWrittenDay { note, day } => {
                let time = self.last_event_time;
                if self
                    .library
                    .set_written_day(note, day, self.wall_time(time))
                {
                    self.save(time);
                    self.requests.push(HostRequest::Frame);
                }
            }
        }
    }

    fn follow_model(&mut self, before: &Watched, time: HostTime) {
        let action = &before.action;
        if self.model.selection() != before.model.selection() {
            self.mouse_buttons_held.follow_changed_selection();
            self.forget_spelling_menu();
        }
        let toolbar = self.model.toolbar();
        let toolbar_before = before.model.toolbar();
        if toolbar == ToolbarShowing::Shown
            && (toolbar_before == ToolbarShowing::Hidden || action.shows_toolbar())
        {
            self.follow_toolbar_shown();
        }
        if toolbar_before == ToolbarShowing::Shown && toolbar == ToolbarShowing::Hidden {
            self.follow_toolbar_hidden(action.named() == Some(NamedAction::Cancel));
        }
        if matches!(action, Action::FocusWindow(_)) {
            self.caret_blink.restart(time);
            self.requests.push(HostRequest::Frame);
        }
        self.follow_open_sidebars(before.model.open_sidebars(), time);
        if before.model.current_notebook().is_some()
            && self.model.current_notebook() != before.model.current_notebook()
        {
            self.follow_switched_notebook();
        }
        self.follow_dates_read(before.model.dates_read());
        self.follow_note_order(before.model.note_order(), time);
        self.follow_search_text(before.model.search_text());
        self.follow_search_mode(before.model.search_mode());
        self.follow_note_list_shows(before.model.note_list_shows(), time);
        self.advance_chrome(time);
        self.start_text_input();
    }

    fn carry_out_ask(&mut self, ask: Ask, time: HostTime) {
        match ask {
            Ask::Reveal(position) => self.reveal(position),
            Ask::JumpToNotebookEnd(end) => {
                if let Some(view) = self.view.as_mut() {
                    match end {
                        NotebookEnd::Start => view.scroll_to_start(),
                        NotebookEnd::End => view.scroll_to_end(),
                    }
                }
                self.jumped();
            }
            Ask::JumpToNoteView(note) => {
                let covered_top = self.covered_top();
                if let Some(view) = self.view.as_mut()
                    && let Some(offset) = view.viewport_offset_at_note(note, covered_top)
                {
                    view.scroll_to(offset);
                    self.scroller_move = Some(ScrollerMove::Jump);
                    self.notebook_view_scrolling.note_gone_to = Some(note);
                }
            }
            Ask::WriteClipboard { content, cut } => self.write_clipboard(content, cut),
            Ask::ReadClipboard(style) => self.read_clipboard(style),
            Ask::ShowEditMenu => self.requests.push(HostRequest::ShowEditMenu),
            Ask::EndPlatformComposing => self.end_platform_composing(),
            Ask::RaiseKeyboard => self.raise_keyboard(),
            Ask::FocusNotebookView => self.focus_notebook_view(),
            Ask::FocusSearchField => {
                self.keep_note_list_in_place(time);
                self.ask_for_focus(
                    notebook_notes_sidebar::SEARCH_FIELD,
                    interface_kit::FocusCause::App,
                );
            }
            Ask::ShowSearchHit { block, found_word } => {
                self.show_search_hit(block, &found_word);
            }
            Ask::TellTextInput(change) => {
                self.caret_blink.restart(time);
                self.requests.push(HostRequest::Frame);
                self.report_own_change(change == TextInputChange::TextAndSelection);
            }
            Ask::TellTextInputAfterTyping => {
                self.text_input_owed_a_change = true;
                self.requests.push(HostRequest::Frame);
            }
        }
    }

    fn follow_text_input(&mut self, before: &Watched, reveals: bool, time: HostTime) {
        if matches!(
            before.action,
            Action::Type { .. }
                | Action::Compose { .. }
                | Action::MakeReplacements {
                    known_to_text_input: true,
                    ..
                }
        ) {
            self.keep_input_stretch_after_typing();
        }
        let selection_moved = self.model.text_selection() != before.model.text_selection();
        if reveals || selection_moved || matches!(before.action, Action::SelectFromPlatform(_)) {
            self.caret_blink.restart(time);
        }
    }

    const fn jumped(&mut self) {
        self.scroller_move = Some(ScrollerMove::Jump);
    }

    pub(super) fn ask_for_service(&mut self, service: ServiceRequest) -> host_contract::RequestId {
        let id = self.service_ids.next_id();
        self.requests.push(HostRequest::Service { id, service });
        id
    }
}
