use std::ops::Range;

use notebook_model::{BlockId, NoteId, Selection, TextOffset, TextPosition};

use super::applying::Applying;
use super::read_first::BlockInNote;
use super::{
    Ask, InterfaceModel, LoadedNotebook, ReadFirst, SidebarArrangement, TextInputChange,
    ToolbarShowing,
};
use crate::actions::Sidebar;

/// Where a search hit's first match is: the block of its note that holds it, and the match in that block's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    /// The block, with its note and its place in the note, so that it can be read when it is not loaded.
    pub block: BlockInNote,
    /// The block's id.
    pub block_id: BlockId,
    /// The match, in the block's text: empty at its start when the words cannot be told apart in it.
    pub text: Range<TextOffset>,
}

impl SearchMatch {
    /// The note the match is in.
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

    pub(super) fn search(&mut self, text: String) -> bool {
        let changed = self.search_text != text;
        if !text.is_empty() {
            self.note_list_shows = super::NoteListShows::Notes;
        }
        self.search_text = text;
        changed
    }

    pub(super) fn open_search_match(
        &mut self,
        found: SearchMatch,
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
        let selected = if fits(found.text.start) && fits(found.text.end) {
            found.text
        } else {
            let start = TextPosition::start_of(found.block_id).text_offset;
            start..start
        };
        self.set_selection(Selection {
            anchor: TextPosition::new(found.block_id, selected.start),
            head: TextPosition::new(found.block_id, selected.end),
        });
        self.toolbar = ToolbarShowing::Hidden;
        applying.ask(Ask::ShowSearchMatch {
            block: found.block_id,
            text: selected,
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
        applying.ask(Ask::FocusSearchField);
        true
    }
}
