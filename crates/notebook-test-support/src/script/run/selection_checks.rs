use notebook_model::{Selection, TextPosition};

use super::ScriptRun;
use crate::script::steps::PositionName;

impl ScriptRun {
    pub(super) fn check_caret(&self, position: PositionName) -> Result<(), String> {
        let expected = format!("the caret at {position}");
        let Some(selection) = self.host.app().selection() else {
            return Err(format!("expected {expected}, but there is no selection"));
        };
        if self.is_at(selection.head, position)? && selection.is_caret() {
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
        if self.is_at(selection.anchor, anchor)? && self.is_at(selection.head, head)? {
            return Ok(());
        }
        Err(format!("expected {expected}, but {}", self.said(selection)))
    }

    fn is_at(&self, position: TextPosition, named: PositionName) -> Result<bool, String> {
        let block = self.names.block(named.block)?;
        Ok(position.block == block && position.offset.get() == named.offset)
    }

    fn said(&self, selection: Selection) -> String {
        let named = |position: TextPosition| {
            let block = self.names.name_of(position.block).map_or_else(
                || "a block the library does not name".to_owned(),
                |name| name.to_string(),
            );
            format!("{block} offset {}", position.offset.get())
        };
        if selection.is_caret() {
            format!("it is a caret at {}", named(selection.head))
        } else {
            format!(
                "it is a selection from {} to {}",
                named(selection.anchor),
                named(selection.head)
            )
        }
    }
}
