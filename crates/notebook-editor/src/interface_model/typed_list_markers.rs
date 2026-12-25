use notebook_editing::{Edit, StepJoining, kind_of_typed_list_marker};
use notebook_model::{Block, Formats, Kind, TextOffset, TextPosition};

use super::applying::Applying;
use super::{Ask, ContentChange, InterfaceModel, LoadedNotebook, ReadFirst};

impl InterfaceModel {
    pub(super) fn start_list_at_typed_marker(
        &mut self,
        typed: &str,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<(), ReadFirst> {
        let types_the_space = typed == " " || kind_of_typed_list_marker(typed).is_some();
        if !types_the_space {
            return Ok(());
        }
        let Some(after_marker) = self.text_selection() else {
            return Ok(());
        };
        let Some(caret) = after_marker.caret_position() else {
            return Ok(());
        };
        let Some(kind) = applying
            .block_last_put(caret.block)
            .and_then(|block| kind_marked_before(caret, block))
        else {
            return Ok(());
        };
        let set_kind = Edit::SetKind {
            first: caret.block,
            last: caret.block,
            kind,
        };
        let take_marker_out = Edit::ReplaceText {
            block: caret.block,
            start: TextOffset::START,
            end: caret.text_offset,
            text: String::new(),
            formats: Formats::NONE,
        };
        if (applying.edit_reading_notes(&set_kind, after_marker, StepJoining::Alone)?).is_none() {
            return Ok(());
        }
        let marker_out =
            applying.edit_reading_notes(&take_marker_out, after_marker, StepJoining::Alone)?;
        debug_assert!(
            marker_out.is_some(),
            "a block whose kind was just set takes a deletion of its own text"
        );
        let Some(after) = marker_out else {
            return Ok(());
        };
        self.set_text_selection(after);
        applying.change(ContentChange::JoinLatestUndoSteps);
        self.keep_typing_format_at(after_marker);
        applying.ask(Ask::Reveal(after.head));
        applying.ask(Ask::TellTextInputAfterTyping);
        Ok(())
    }
}

fn kind_marked_before(caret: TextPosition, block: &Block) -> Option<Kind> {
    if block.kind() != Kind::Body {
        return None;
    }
    kind_of_typed_list_marker(block.text().get(..caret.text_offset.get())?)
}
