use std::ops::Range;

use notebook_model::{BlockId, NoteId, TextOffset, TextPosition, TextSelection};

use super::applying::Applying;
use super::read_first::BlockInNote;
use super::{
    Ask, InterfaceModel, LoadedNotebook, ReadFirst, SidebarArrangement, TextInputChange,
    ToolbarShowing,
};
use crate::actions::Sidebar;

/// Where a search hit is: the block of its note that holds its first found word, and that found word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHitPlace {
    /// The block, with its note and its place in the note, so that it can be read when it is not loaded.
    pub block: BlockInNote,
    /// The block's id.
    pub block_id: BlockId,
    /// The first found word, in the block's text: empty at its start when the words cannot be told apart in it.
    pub found_word: Range<TextOffset>,
}

/// Whether the notes sidebar shows its search field in place of the search button and the notebook switcher, from a
/// press of the button until the person leaves it, with or without search text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchMode {
    /// The search button and the notebook switcher show.
    #[default]
    Off,
    /// The search field shows.
    On,
}

impl SearchHitPlace {
    /// The search hit's note.
    #[must_use]
    pub const fn note(&self) -> NoteId {
        self.block.note
    }
}

impl InterfaceModel {
    /// What the note list is searched for: empty when it is not searched.
    #[must_use]
    pub fn search_text(&self) -> &str {
        &self.search_text
    }

    /// Whether the notes sidebar shows its search field.
    #[must_use]
    pub const fn search_mode(&self) -> SearchMode {
        self.search_mode
    }

    pub(super) fn leave_search(&mut self) -> bool {
        let changed = self.search_mode == SearchMode::On || !self.search_text.is_empty();
        self.search_mode = SearchMode::Off;
        self.search_text.clear();
        changed
    }

    pub(super) fn search(&mut self, text: String) -> bool {
        let changed = self.search_text != text;
        if !text.is_empty() {
            self.note_list_shows = super::NoteListShows::Notes;
            self.search_mode = SearchMode::On;
        }
        self.search_text = text;
        changed
    }

    pub(super) fn open_search_hit(
        &mut self,
        found: SearchHitPlace,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if !applying
            .notes()
            .iter()
            .any(|held| held.note == found.note())
        {
            return Ok(false);
        }
        if applying.run().block(found.block_id).is_none() {
            applying.read(ReadFirst::AroundBlock(found.block))?;
        }
        let Some(note_block) = applying.run().block(found.block_id) else {
            return Ok(false);
        };
        let text = note_block.block.text();
        let fits = |offset: TextOffset| TextOffset::new(text, offset.get()).is_ok();
        let selected = if fits(found.found_word.start) && fits(found.found_word.end) {
            found.found_word
        } else {
            let start = TextPosition::start_of(found.block_id).text_offset;
            start..start
        };
        self.set_text_selection(TextSelection {
            anchor: TextPosition::new(found.block_id, selected.start),
            head: TextPosition::new(found.block_id, selected.end),
        });
        self.toolbar = ToolbarShowing::Hidden;
        applying.ask(Ask::ShowSearchHit {
            block: found.block_id,
            found_word: selected,
        });
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        if self.sidebar_arrangement == SidebarArrangement::Strip {
            self.open_sidebars.notes = false;
        }
        Ok(true)
    }

    pub(super) fn start_search(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let open = match self.sidebar_arrangement {
            SidebarArrangement::Beside => super::OpenSidebars {
                notes: true,
                ..self.open_sidebars
            },
            SidebarArrangement::Strip => super::OpenSidebars {
                notes: true,
                info: false,
            },
        };
        let _ = self.set_open_sidebars(open);
        self.chrome.keep_in_full(Sidebar::Notes);
        self.search_mode = SearchMode::On;
        self.note_list_shows = super::NoteListShows::Notes;
        applying.ask(Ask::FocusSearchField);
        true
    }
}
