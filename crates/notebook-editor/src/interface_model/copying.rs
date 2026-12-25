use host_contract::{ClipboardContent, ClipboardRepresentation};
use notebook_editing::{
    CopiedNoteDate, FRAGMENT_FORMAT, TEXT_WITHOUT_NOTE_DATES_FORMAT, fragment_bytes,
    lift_fragment_with_plain_text, lift_markdown,
};
use notebook_model::{BlockId, NoteBlock, Selection};

use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook};
use crate::actions::NamedAction;

impl InterfaceModel {
    pub(super) fn copy(
        &self,
        action: NamedAction,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(selection) = self.selection() else {
            return false;
        };
        let note_dates = note_dates_copied(selection, applying);
        let lifted = match note_dates.as_slice() {
            [alone] if selection.holds_a_note_date_alone() => Ok((
                CopiedNoteDate::fragment_of_a_note_date_alone(),
                alone.words.clone(),
            )),
            _ => lift_fragment_with_plain_text(
                applying.run(),
                selection.text(),
                &note_dates,
                applying.list_numbering_before_run(),
            ),
        };
        let Ok((fragment, plain_text)) = lifted else {
            return false;
        };
        let mut representations = vec![ClipboardRepresentation {
            format: FRAGMENT_FORMAT.to_owned(),
            bytes: fragment_bytes(&fragment),
        }];
        if !note_dates.is_empty() {
            representations.push(ClipboardRepresentation {
                format: TEXT_WITHOUT_NOTE_DATES_FORMAT.to_owned(),
                bytes: text_without_note_dates(selection, applying).into_bytes(),
            });
        }
        representations.push(ClipboardRepresentation::plain_text(&plain_text));
        let content = ClipboardContent { representations };
        applying.ask(Ask::WriteClipboard {
            content,
            cut: (action == NamedAction::Cut).then(|| selection.text()),
        });
        true
    }

    pub(super) fn copy_as_markdown(
        &self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        let Some(selection) = self.selection() else {
            return false;
        };
        let note_dates = note_dates_copied(selection, applying);
        let lifted = match note_dates.as_slice() {
            [alone] if selection.holds_a_note_date_alone() => Ok(alone.markdown()),
            _ => lift_markdown(
                applying.run(),
                selection.text(),
                &note_dates,
                applying.list_numbering_before_run(),
            ),
        };
        let Ok(markdown) = lifted else {
            return false;
        };
        if markdown.is_empty() {
            return false;
        }
        applying.ask(Ask::WriteClipboard {
            content: ClipboardContent {
                representations: vec![ClipboardRepresentation::plain_text(&markdown)],
            },
            cut: None,
        });
        true
    }
}

fn text_without_note_dates(
    selection: Selection,
    applying: &Applying<'_, impl LoadedNotebook>,
) -> String {
    lift_fragment_with_plain_text(
        applying.run(),
        selection.text(),
        &[],
        applying.list_numbering_before_run(),
    )
    .map_or_else(|_| String::new(), |(_, plain_text)| plain_text)
}

fn note_dates_copied(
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
