use geometry::Point;
use host_contract::{EventOutcome, HostRequest, HostTime};
use notebook_editing::{Edit, StepJoining};
use notebook_editor::{Action, indent_edit, kind_edit, move_edit};
use notebook_model::{Block, BlockId, Kind, Selection};
use notebook_store::NoteBlock;

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn run_kind_action(&mut self, action: Action, time: HostTime) -> EventOutcome {
        let Some(selection) = self.selection else {
            return EventOutcome::Ignored;
        };
        self.load_blocks_beside(selection.head);
        self.load_blocks_beside(selection.anchor);
        let touched = self.blocks_touched_by(selection);
        let edit = kind_edit(action, &touched)
            .or_else(|| indent_edit(action, &touched))
            .or_else(|| move_edit(action, &touched));
        if edit.is_some_and(|edit| self.apply_edit_joining(&edit, StepJoining::Alone)) {
            self.show_selection_moved(time, true);
        }
        EventOutcome::Handled
    }

    pub(super) fn checkbox_at(&self, point: Point) -> Option<BlockId> {
        let placing = self.placing_caret()?;
        let placed = placing.block_at(placing.notebook_y(point))?;
        let checkbox = self.layouts.get(&placed.block)?.checkbox_rect()?;
        let in_block = placing.point_in_block(placed, point);
        let inside = (checkbox.origin.x..=checkbox.origin.x + checkbox.size.width)
            .contains(&in_block.x)
            && (checkbox.origin.y..=checkbox.origin.y + checkbox.size.height).contains(&in_block.y);
        inside.then_some(placed.block)
    }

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
        let place = |block: BlockId| {
            loaded
                .iter()
                .position(|note_block| note_block.block.id() == block)
        };
        match (place(selection.anchor.block), place(selection.head.block)) {
            (Some(anchor), Some(head)) => loaded[anchor.min(head)..=anchor.max(head)].to_vec(),
            _ => Vec::new(),
        }
    }
}
