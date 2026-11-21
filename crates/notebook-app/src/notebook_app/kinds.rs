use host_contract::{EventOutcome, HostRequest, HostTime};
use notebook_editing::{Edit, StepJoining};
use notebook_model::{Block, BlockId, Kind, Selection};
use notebook_store::NoteBlock;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn check_by_press(&mut self, block: BlockId, time: HostTime) -> EventOutcome {
        let Some(Kind::Checkbox { checked }) = self.loaded_block(block).map(Block::kind) else {
            return EventOutcome::Ignored;
        };
        self.library.end_undo_step();
        let edit = Edit::SetChecked {
            first: block,
            last: block,
            checked: !checked,
        };
        if self.apply_edit_joining(&edit, StepJoining::Alone) {
            self.caret_blink.restart(time);
            self.requests.push(HostRequest::Frame);
            self.report_own_change(true);
        }
        EventOutcome::Handled
    }

    pub(super) fn blocks_touched_by(&self, selection: Selection) -> Vec<NoteBlock> {
        let loaded = self.library.loaded_blocks();
        let place = |block: BlockId| self.library.place_of(block);
        match (place(selection.anchor.block), place(selection.head.block)) {
            (Some(anchor), Some(head)) => loaded[anchor.min(head)..=anchor.max(head)].to_vec(),
            _ => Vec::new(),
        }
    }
}
