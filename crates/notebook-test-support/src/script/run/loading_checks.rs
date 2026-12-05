use notebook_model::BlockId;

use super::ScriptRun;
use crate::script::steps::BlockName;

impl ScriptRun {
    pub(super) fn check_only_blocks_loaded(
        &self,
        first: BlockName,
        last: BlockName,
    ) -> Result<(), String> {
        let expected = format!("the blocks from {first} to {last} loaded and no others");
        let loaded = self.host.app().loaded_blocks();
        let (Some(loaded_first), Some(loaded_last)) = (loaded.first(), loaded.last()) else {
            return Err(format!("expected {expected}, but no block is loaded"));
        };
        if *loaded_first == self.names.block(first)? && *loaded_last == self.names.block(last)? {
            return Ok(());
        }
        Err(format!(
            "expected {expected}, but the loaded blocks run from {} to {}",
            self.named(*loaded_first),
            self.named(*loaded_last)
        ))
    }

    pub(super) fn check_no_block_loaded_twice(&self) -> Result<(), String> {
        let loaded = self.host.app().loaded_blocks();
        let twice: Vec<String> = loaded
            .iter()
            .enumerate()
            .filter(|&(place, block)| loaded[..place].contains(block))
            .map(|(_, block)| self.named(*block))
            .collect();
        if twice.is_empty() {
            return Ok(());
        }
        Err(format!(
            "expected no block loaded twice, but {} is",
            twice.join(", ")
        ))
    }

    fn named(&self, block: BlockId) -> String {
        self.names.name_of(block).map_or_else(
            || "a block the library does not name".to_owned(),
            |name| name.to_string(),
        )
    }
}
