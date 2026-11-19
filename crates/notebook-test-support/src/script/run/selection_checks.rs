use notebook_model::TextPosition;

use super::ScriptRun;
use crate::script::steps::{BlockName, PositionName};

impl ScriptRun {
    pub(super) fn check_caret(&self, block: BlockName, offset: usize) -> Result<(), String> {
        let expected = format!("the caret at {block} offset {offset}");
        let expected_block = self.names.block(block)?;
        let Some(selection) = self.host.app().selection() else {
            return Err(format!("expected {expected}, but there is no selection"));
        };
        let Some(caret) = selection.caret_position() else {
            return Err(format!(
                "expected {expected}, but the selection is not a caret"
            ));
        };
        if caret.block == expected_block && caret.offset.get() == offset {
            return Ok(());
        }
        let found = self.names.name_of(caret.block).map_or_else(
            || "a block the library does not name".to_owned(),
            |name| name.to_string(),
        );
        Err(format!(
            "expected {expected}, but it is at {found} offset {}",
            caret.offset.get()
        ))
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
        let expected_ends = (
            (self.names.block(anchor.block)?, anchor.offset),
            (self.names.block(head.block)?, head.offset),
        );
        let found_ends = (
            (selection.anchor.block, selection.anchor.offset.get()),
            (selection.head.block, selection.head.offset.get()),
        );
        if found_ends == expected_ends {
            return Ok(());
        }
        let said = |position: TextPosition| {
            self.names.name_of(position.block).map_or_else(
                || "a block the library does not name".to_owned(),
                |name| format!("{name} offset {}", position.offset.get()),
            )
        };
        Err(format!(
            "expected {expected}, but it is from {} to {}",
            said(selection.anchor),
            said(selection.head)
        ))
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
}
