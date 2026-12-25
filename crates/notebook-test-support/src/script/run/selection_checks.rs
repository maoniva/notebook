use notebook_model::{Selection, TextPosition};

use super::ScriptRun;
use crate::script::steps::{BlockName, PositionName};

impl ScriptRun {
    pub(super) fn check_caret(&self, position: PositionName) -> Result<(), String> {
        let expected = format!("the caret at {position}");
        let Some(selection) = self.host.app().selection() else {
            return Err(format!("expected {expected}, but there is no selection"));
        };
        if self.is_at(selection.text().head, position)? && selection.is_caret() {
            return Ok(());
        }
        Err(format!("expected {expected}, but {}", self.said(selection)))
    }

    pub(super) fn check_selection(
        &self,
        anchor: PositionName,
        head: PositionName,
    ) -> Result<(), String> {
        let expected = format!("the selection from {anchor} to {head}");
        let Some(selection) = self.host.app().selection() else {
            return Err(format!("expected {expected}, but there is no selection"));
        };
        if self.is_at(selection.text().anchor, anchor)?
            && self.is_at(selection.text().head, head)?
        {
            return Ok(());
        }
        Err(format!("expected {expected}, but {}", self.said(selection)))
    }

    pub(super) fn check_blocks_loaded(
        &self,
        first: BlockName,
        last: BlockName,
    ) -> Result<(), String> {
        let loaded = self.host.app().loaded_blocks();
        let missing = self
            .names
            .blocks_from(first, last)?
            .into_iter()
            .find(|block| !loaded.contains(block));
        missing.map_or(Ok(()), |block| {
            let name = self
                .names
                .name_of(block)
                .map_or_else(|| "a block".to_owned(), |name| name.to_string());
            Err(format!(
                "expected every block from {first} to {last} loaded, but {name} is not"
            ))
        })
    }

    fn is_at(&self, position: TextPosition, named: PositionName) -> Result<bool, String> {
        let block = self.names.block(named.block)?;
        Ok(position.block == block && position.text_offset.get() == named.text_offset)
    }

    fn said(&self, selection: Selection) -> String {
        let named = |position: TextPosition| {
            let block = self.names.name_of(position.block).map_or_else(
                || "a block the library does not name".to_owned(),
                |name| name.to_string(),
            );
            format!("{block} offset {}", position.text_offset.get())
        };
        let text = selection.text();
        if selection.is_caret() {
            format!("it is a caret at {}", named(text.head))
        } else {
            format!(
                "it is a selection from {} to {}",
                named(text.anchor),
                named(text.head)
            )
        }
    }
}
