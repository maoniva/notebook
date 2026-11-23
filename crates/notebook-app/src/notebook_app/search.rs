use std::collections::{HashMap, HashSet};
use std::ops::Range;

use geometry::Rect;
use host_contract::{
    ClipboardContent, ClipboardRepresentation, EventOutcome, HostEvent, HostEventKind, HostRequest,
    HostTime, PLAIN_TEXT_FORMAT, PointerPhase, ScrollerMove, ServiceRequest, TextInputDocument,
    TextInputRequest,
};
use interface_kit::{FieldClipboard, FieldEnd, FieldHost, FocusCause};
use notebook_drawing::FoundWordDrawn;
use notebook_editor::{Action, BlockInNote, SearchHitPlace};
use notebook_model::{BlockId, TextOffset, TextPosition};
use notebook_notes_sidebar::{SEARCH_FIELD, SearchRow, search_snippet};
use notebook_store::{PlaceRequest, SearchHit};
use notebook_view::ViewportAnchor;

use super::NotebookApp;
use super::keyboard_focus::NOTEBOOK_VIEW;

impl NotebookApp {
    /// The notes sidebar's search field's text, or `None` while the field does not show.
    ///
    /// A script reads it as a control's value too; this says what the app holds while the sidebar is closed.
    #[must_use]
    pub fn search_field_text(&self) -> Option<&str> {
        self.sidebars
            .search_field
            .as_ref()
            .filter(|field| field.shows())
            .map(notebook_notes_sidebar::SearchField::text)
    }

    /// Whether the note list shows the answer to a search for what the search field holds, or nothing is searched.
    ///
    /// The search runs on the storage thread and the app never waits for it, so this is how a measurement sees that
    /// the answer is in.
    #[must_use]
    pub fn search_is_answered(&self) -> bool {
        let text = self.model.search_text();
        text.is_empty()
            || self
                .library
                .search_answer()
                .is_some_and(|answer| answer.text == text && self.library.text_searched() == text)
    }

    pub(super) fn search_field_has_focus(&self) -> bool {
        self.keyboard_focus.focused() == SEARCH_FIELD
            && self
                .sidebars
                .search_field
                .as_ref()
                .is_some_and(notebook_notes_sidebar::SearchField::shows)
    }

    pub(super) fn search_field_document(&mut self) -> Option<&mut dyn TextInputDocument> {
        if !self.search_field_has_focus() {
            return None;
        }
        self.sidebars
            .search_field
            .as_mut()
            .map(notebook_notes_sidebar::SearchField::text_input)
    }

    pub(super) fn search_field_contains(&self, point: geometry::Point) -> bool {
        self.sidebars
            .search_field
            .as_ref()
            .is_some_and(|field| field.contains(point))
    }

    pub(super) fn search_field_text_contains(&self, point: geometry::Point) -> bool {
        self.sidebars
            .search_field
            .as_ref()
            .is_some_and(|field| field.text_contains(point))
    }

    pub(super) fn search_field_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let offered = match &event.kind {
            HostEventKind::Pointer(pointer) => {
                pointer.phase != PointerPhase::Down || self.search_field_contains(pointer.position)
            }
            HostEventKind::Key(_) | HostEventKind::TextCommand(_) => self.search_field_has_focus(),
            _ => false,
        };
        if !offered {
            return None;
        }
        let pressed_on = matches!(&event.kind, HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down);
        if pressed_on && !self.search_field_has_focus() {
            self.focus_search_field(FocusCause::Pointer, event.time);
        }
        let host = self.search_field_host()?;
        let field = self.sidebars.search_field.as_mut()?;
        field.lay_out(&mut self.fonts);
        let response = field.handle_event(event, host);
        field.lay_out(&mut self.fonts);
        if response.redraw || response.text_changed {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(changes) = response.tell_text_input {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        self.ask_clipboard_for_search_field(response.clipboard);
        match response.finished {
            Some(FieldEnd::Cancelled) => self.cancel_in_search_field(event.time),
            Some(FieldEnd::Submitted) | None => {}
        }
        self.follow_search_field(event.time);
        let key_with_text = matches!(&event.kind, HostEventKind::Key(key) if key.text.is_some());
        if response.taken || response.finished.is_some() {
            Some(EventOutcome::Handled)
        } else if key_with_text && !self.key_names_an_action(event) {
            Some(EventOutcome::Ignored)
        } else {
            None
        }
    }

    fn key_names_an_action(&self, event: &HostEvent) -> bool {
        let (HostEventKind::Key(key), Some(state)) = (&event.kind, self.host_state) else {
            return false;
        };
        notebook_editor::action_for_key(key, state.abilities.key_conventions).is_some()
    }

    fn ask_clipboard_for_search_field(&mut self, clipboard: Option<FieldClipboard>) {
        match clipboard {
            Some(FieldClipboard::Write(text)) => {
                let content = ClipboardContent {
                    representations: vec![ClipboardRepresentation::plain_text(&text)],
                };
                self.ask_for_service(ServiceRequest::WriteClipboard(content));
            }
            Some(FieldClipboard::Read) => {
                let id = self.ask_for_service(ServiceRequest::ReadClipboard {
                    formats: vec![PLAIN_TEXT_FORMAT.to_owned()],
                });
                self.clipboard.field_paste = Some(id);
            }
            None => {}
        }
    }

    pub(super) fn paste_into_search_field(&mut self, text: &str) {
        let Some(field) = self.sidebars.search_field.as_mut() else {
            return;
        };
        let response = field.paste(text);
        field.lay_out(&mut self.fonts);
        if let Some(changes) = response.tell_text_input {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Changed(changes)));
        }
        self.requests.push(HostRequest::Frame);
        self.follow_search_field(self.last_event_time);
    }

    fn cancel_in_search_field(&mut self, time: HostTime) {
        let Some(field) = self.sidebars.search_field.as_mut() else {
            return;
        };
        if field.text().is_empty() {
            let before = self.keyboard_focus.focused();
            self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::Key);
            self.follow_keyboard_focus(before, time);
            return;
        }
        field.clear();
        field.lay_out(&mut self.fonts);
        self.requests
            .push(HostRequest::TextInput(TextInputRequest::Changed(
                host_contract::InputChanges {
                    text: true,
                    selection: true,
                    geometry: true,
                },
            )));
    }

    fn search_field_host(&self) -> Option<FieldHost> {
        let state = self.host_state?;
        Some(FieldHost {
            key_conventions: state.abilities.key_conventions,
            double_click_interval: state.preferences.double_click_interval,
            draws_caret: state.abilities.draws_caret,
            draws_selection: state.abilities.draws_selection,
        })
    }

    pub(super) fn focus_search_field(&mut self, cause: FocusCause, time: HostTime) {
        let before = self.keyboard_focus.focused();
        self.keyboard_focus.move_to(SEARCH_FIELD, cause);
        self.follow_keyboard_focus(before, time);
    }

    pub(super) fn follow_search_field_focus(&mut self, before: interface_kit::ControlId) {
        let focused = self.keyboard_focus.focused() == SEARCH_FIELD;
        if let Some(field) = self.sidebars.search_field.as_mut() {
            field.set_focused(focused);
        }
        let was = before == SEARCH_FIELD;
        if focused && !was {
            if let Some(field) = self.sidebars.search_field.as_ref() {
                let content_type = field.content_type();
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::Start {
                        content_type,
                        scroller: None,
                    }));
                self.requests
                    .push(HostRequest::TextInput(TextInputRequest::RaiseKeyboard));
            }
        } else if was && !focused && self.keyboard_focus.focused() != NOTEBOOK_VIEW {
            self.requests
                .push(HostRequest::TextInput(TextInputRequest::Stop));
        }
    }

    pub(super) fn follow_search_field(&mut self, time: HostTime) {
        let Some(text) = self
            .sidebars
            .search_field
            .as_ref()
            .map(|field| field.text().to_owned())
        else {
            return;
        };
        if text != self.model.search_text() {
            self.apply_action(Action::Search(text), time);
        }
    }

    pub(super) fn follow_search_text(&mut self, before: &str) {
        let text = self.model.search_text().to_owned();
        if text == before {
            return;
        }
        self.found_word_shown = None;
        let emptied_by_an_action = self
            .sidebars
            .search_field
            .as_ref()
            .is_some_and(|field| field.text() != text);
        if emptied_by_an_action {
            if let Some(field) = self.sidebars.search_field.as_mut() {
                field.clear();
                field.lay_out(&mut self.fonts);
            }
            if self.keyboard_focus.focused() == SEARCH_FIELD {
                let before = self.keyboard_focus.focused();
                self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::App);
                self.follow_keyboard_focus(before, self.last_event_time);
            }
        }
        if !text.is_empty() {
            self.save(self.last_event_time);
        }
        if self.library.text_searched() != text {
            self.library.search(&text);
        }
        self.keep_note_list_in_place(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }

    /// The rectangles the last frame filled behind the found word of the search hit opened last, in the order it drew them.
    ///
    /// A host sees the frame's pixels but not which of them mark the found word, so this is how a script sees where it was
    /// drawn.
    #[must_use]
    pub fn found_word_rects_drawn(&self) -> &[Rect] {
        &self.last_frame.found_word_rects
    }

    pub(super) fn found_word_drawn(&self) -> Option<FoundWordDrawn<'_>> {
        self.found_word_shown
            .as_ref()
            .map(|(block, found_word)| FoundWordDrawn {
                block: *block,
                found_word,
            })
    }

    pub(super) fn read_around_search_hit(&mut self, block: BlockInNote) {
        let blocks_per_screen = self.blocks_per_screen();
        self.library.load_around(PlaceRequest {
            note: block.note,
            order: block.order,
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen * 2,
            note_order: self.library.note_order(),
        });
        self.take_in_read_note();
    }

    pub(super) fn show_search_hit(&mut self, block: BlockId, found_word: &Range<TextOffset>) {
        self.found_word_shown = Some((block, found_word.start.get()..found_word.end.get()));
        if let Some(view) = self.view.as_mut() {
            view.set_viewport_anchor(ViewportAnchor {
                block,
                distance_below_viewport_top: i64::from(view.viewport_height() / 3),
            });
            self.scroller_move = Some(ScrollerMove::Jump);
        }
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn let_go_of_found_word_edited(&mut self, put: &HashSet<BlockId>) {
        if self
            .found_word_shown
            .as_ref()
            .is_some_and(|(block, _)| put.contains(block))
        {
            self.found_word_shown = None;
        }
    }

    pub(super) fn search_again(&mut self) {
        let text = self.model.search_text().to_owned();
        if !text.is_empty() {
            self.library.search(&text);
        }
    }

    pub(super) fn search_rows(&self) -> Option<Vec<SearchRow>> {
        if self.model.search_text().is_empty() {
            return None;
        }
        let answer = self.library.search_answer()?;
        let notes = &self.library.notebook()?.notes;
        let places: HashMap<_, _> = notes
            .iter()
            .enumerate()
            .map(|(place, note)| (note.id, place))
            .collect();
        let mut rows: Vec<SearchRow> = answer
            .hits
            .iter()
            .filter_map(|hit| {
                Some(SearchRow {
                    note: *places.get(&hit.note)?,
                    snippet: search_snippet(hit),
                    opens: search_hit_place(hit),
                })
            })
            .collect();
        rows.sort_by_key(|row| row.note);
        Some(rows)
    }

    pub(super) fn take_in_search_answer(&mut self) {
        if self.library.took_in_search_answer() {
            self.keep_note_list_in_place(self.last_event_time);
            self.requests.push(HostRequest::Frame);
        }
    }
}

fn search_hit_place(hit: &SearchHit) -> SearchHitPlace {
    let start = TextPosition::start_of(hit.block).text_offset;
    SearchHitPlace {
        block: BlockInNote {
            note: hit.note,
            order: hit.order,
        },
        block_id: hit.block,
        found_word: hit.found_words.first().cloned().unwrap_or(start..start),
    }
}
