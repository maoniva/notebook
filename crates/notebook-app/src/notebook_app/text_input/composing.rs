use std::collections::HashSet;

use geometry::Rect;
use host_contract::{HostRequest, InputOffset, InputRange, TextInputRequest};
use notebook_drawing::{
    ComposingText, ComposingUnderline, ViewportPicture, composing_underlines, lay_out_block,
};
use notebook_editor::{Action, Composition};
use notebook_model::{Block, BlockId};

use crate::environment::text_layout_environment;
use crate::notebook_app::NotebookApp;

impl NotebookApp {
    /// The composing block as it is shown, with the composing text in it.
    pub(in crate::notebook_app) fn shown_composing_block(&self) -> Option<Block> {
        let composition = self.model.composition()?;
        let block = self.loaded_block(composition.block())?;
        Some(composition.shown_block(block))
    }

    pub(super) fn composing_input_range(&self) -> Option<InputRange> {
        let composition = self.model.composition()?;
        let block_start = self.input_text().block_range(composition.block())?.start.0;
        let in_block = composition.in_shown_block();
        Some(InputRange {
            start: InputOffset(block_start + in_block.start),
            end: InputOffset(block_start + in_block.end),
        })
    }

    pub(in crate::notebook_app) fn end_composition_for_own_change(&mut self) {
        if self.model.composition().is_some() {
            self.apply_action(Action::FinishComposing, self.last_event_time);
        }
    }

    pub(in crate::notebook_app) fn end_platform_composing(&mut self) {
        self.requests
            .push(HostRequest::TextInput(TextInputRequest::EndComposing));
    }

    /// Lays out the blocks a change of the composition shows differently: the block of a composition let go of as the
    /// library holds it, unless an edit just put it, and the composing block as it is shown.
    pub(in crate::notebook_app) fn follow_composition(
        &mut self,
        before: Option<&Composition>,
        put: &HashSet<BlockId>,
    ) {
        let now = self.model.composition();
        if before == now {
            return;
        }
        let now_block = now.map(Composition::block);
        if let Some(before) = before.map(Composition::block)
            && now_block != Some(before)
            && !put.contains(&before)
            && let Some(block) = self.loaded_block(before).cloned()
        {
            self.show_block_as(&block);
        }
        if let Some(shown) = self.shown_composing_block() {
            self.show_block_as(&shown);
        }
    }

    pub(in crate::notebook_app) fn composing_underlines(
        &self,
        picture: ViewportPicture,
    ) -> Vec<Rect> {
        let Some(shown) = self.shown_composing_block() else {
            return Vec::new();
        };
        let (Some(composing), Some(view)) = (self.shown_composing_text(&shown), self.view.as_ref())
        else {
            return Vec::new();
        };
        composing_underlines(view, &self.layouts, &composing, picture)
    }

    fn shown_composing_text<'a>(&self, shown: &'a Block) -> Option<ComposingText<'a>> {
        let composition = self.model.composition()?;
        let start = composition.in_shown_block().start;
        let underlines = if composition.clauses().is_empty() {
            vec![ComposingUnderline {
                text: composition.in_shown_block(),
                active: false,
            }]
        } else {
            composition
                .clauses()
                .iter()
                .map(|clause| ComposingUnderline {
                    text: start + clause.range.start.0..start + clause.range.end.0,
                    active: clause.active,
                })
                .collect()
        };
        Some(ComposingText {
            block: composition.block(),
            text: shown.text(),
            underlines,
        })
    }

    fn show_block_as(&mut self, block: &Block) {
        let Some(state) = self.host_state else {
            return;
        };
        let id = block.id();
        let list_number = self
            .layouts
            .get(&id)
            .and_then(notebook_drawing::BlockLayout::list_number);
        let layout = lay_out_block(
            &mut self.fonts,
            block,
            list_number,
            text_layout_environment(state, self.model.text_size()),
        );
        let height = i64::from(layout.height());
        let height_before = self
            .layouts
            .insert(id, layout)
            .map_or(0, |before| i64::from(before.height()));
        let note = self
            .library
            .loaded_note_block(id)
            .map(|note_block| note_block.note);
        let summary = note.and_then(|note| {
            self.library
                .notebook()?
                .notes
                .iter()
                .find(|summary| summary.id == note)
                .copied()
        });
        if let (Some(view), Some(summary)) = (self.view.as_mut(), summary) {
            view.change_note(summary.id, summary.block_count, height - height_before);
        }
        self.bring_view_up_to_date();
    }
}
