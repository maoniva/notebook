use notebook_drawing::{
    NOTE_VIEW_MARGINS, NoteContents, TextLayoutEnvironment, Typography, estimated_note_height,
};
use notebook_store::{FingerprintedTextLayoutEnvironment, NoteSummary};
use notebook_view::{LaidOutBlock, LaidOutRun, NoteEntry, NotebookView, ViewportAnchor};

use super::NotebookShell;

/// What the notebook view knows of a note before its blocks are laid out: its saved note height when it holds in
/// `environment`, and an estimate from its counts.
pub fn note_entry(
    summary: &NoteSummary,
    environment: TextLayoutEnvironment,
    saved_heights_hold: bool,
) -> NoteEntry {
    NoteEntry {
        id: summary.id,
        block_count: summary.block_count,
        exact_height: summary.height.filter(|_| saved_heights_hold),
        estimated_height: estimated_note_height(
            NoteContents {
                block_count: summary.block_count,
                text_bytes: summary.text_bytes,
                large_heading_count: summary.large_heading_count,
                small_heading_count: summary.small_heading_count,
            },
            environment,
        ),
    }
}

impl NotebookShell {
    pub(super) fn open_view(
        &self,
        environment: TextLayoutEnvironment,
        run: LaidOutRun,
    ) -> Option<NotebookView> {
        let notebook = self.library.notebook()?;
        let saved_heights_hold = self.launch_environment == Some(environment);
        let notes = notebook
            .notes
            .iter()
            .map(|summary| note_entry(summary, environment, saved_heights_hold))
            .collect();
        let mut view = NotebookView::new(notes, NOTE_VIEW_MARGINS, self.viewport_height());
        view.set_room_below_last_note(self.keyboard_room);
        view.set_note_date_height(Typography::of(environment.type_settings).note_date_height());
        view.set_laid_out_run(run);
        match notebook
            .viewport_anchor
            .and_then(|anchor| Some((anchor.block, anchor.distance_below_viewport_top?)))
        {
            Some((block, distance)) => view.set_viewport_anchor(ViewportAnchor {
                block,
                distance_below_viewport_top: i64::from(distance),
            }),
            None => view.scroll_to_end(),
        }
        Some(view)
    }

    pub(super) fn storage_environment(
        &self,
        environment: TextLayoutEnvironment,
    ) -> FingerprintedTextLayoutEnvironment {
        FingerprintedTextLayoutEnvironment {
            text_width: u32::from(environment.text_width),
            text_size: u32::from(environment.type_settings.text_size),
            layout_fingerprint: environment
                .type_settings
                .fingerprint(self.layout_fingerprint.bytes),
        }
    }

    pub(super) fn laid_out_run(&self) -> LaidOutRun {
        let blocks = self
            .library
            .loaded_blocks()
            .iter()
            .filter_map(|note_block| {
                let block = note_block.block.id();
                Some(LaidOutBlock {
                    note: note_block.note,
                    block,
                    height: self.layouts.get(&block)?.height(),
                })
            })
            .collect();
        let loaded = self.library.loaded_blocks();
        let is_laid_out = |note_block: Option<&notebook_store::NoteBlock>| {
            note_block.is_some_and(|note_block| self.layouts.contains_key(&note_block.block.id()))
        };
        LaidOutRun {
            blocks,
            reaches_start: self.library.reaches_start() && is_laid_out(loaded.first()),
            reaches_end: self.library.reaches_end() && is_laid_out(loaded.last()),
        }
    }
}
