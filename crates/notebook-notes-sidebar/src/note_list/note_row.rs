use std::sync::atomic::AtomicU64;
use std::sync::{Arc, OnceLock};

use interface_kit::{
    ListRow, ListRowLines, Picture, RowAction, RowActionShows, RowSwipeAction, Theme,
    with_kit_fonts,
};
use notebook_model::NoteId;

use super::DELETE_NOTE;
use crate::note_list_rows::FoundNote;
use crate::row_pictures::{ARROW_TURNING_BACK, CROSS, TRASH};

const BLANK_NOTE_ROW: &str = "New Note";

pub(super) static ROWS_REVISIONS: AtomicU64 = AtomicU64::new(1);
pub(super) static LOOK_REVISIONS: AtomicU64 = AtomicU64::new(1);

/// One row of the note list, as its views show it: the row, and its lines, laid out at the row's width the first time
/// it shows and kept while the row stays the same, though its views come and go.
#[derive(Clone, Debug)]
pub struct NoteRow {
    /// The row.
    pub row: ListRow,
    width: f32,
    theme: Theme,
    lines: Arc<OnceLock<ListRowLines>>,
}

impl NoteRow {
    pub(super) fn new(row: ListRow, width: f32, theme: &Theme) -> Self {
        Self {
            row,
            width,
            theme: *theme,
            lines: Arc::default(),
        }
    }

    pub(super) fn lay_out_lines(&self) {
        self.lines.get_or_init(|| self.laid_out_lines());
    }

    pub(super) fn lines_laid_out(&self) -> bool {
        self.lines.get().is_some()
    }

    /// Its lines, laid out with the kit's fonts the first time they are asked for.
    #[must_use]
    pub fn lines(&self) -> &ListRowLines {
        self.lines.get_or_init(|| self.laid_out_lines())
    }

    fn laid_out_lines(&self) -> ListRowLines {
        with_kit_fonts(|fonts| ListRowLines::lay_out(&self.row, self.width, fonts, &self.theme))
    }
}

impl PartialEq for NoteRow {
    fn eq(&self, other: &Self) -> bool {
        self.row == other.row
            && self.width.total_cmp(&other.width).is_eq()
            && self.theme == other.theme
    }
}

pub(super) fn row_actions(deleted: bool) -> Vec<RowAction> {
    if deleted {
        vec![
            row_action(
                "note list restore",
                super::RESTORE,
                ARROW_TURNING_BACK,
                RowActionShows::Always,
            ),
            RowAction {
                destructive: true,
                ..row_action(
                    "note list delete permanently",
                    super::DELETE_PERMANENTLY,
                    TRASH,
                    RowActionShows::Always,
                )
            },
        ]
    } else {
        vec![row_action(
            "note list delete",
            super::DELETE_NOTE,
            CROSS,
            RowActionShows::OnHover,
        )]
    }
}

fn row_action(
    control: &'static str,
    label: &str,
    picture: Picture,
    shows: RowActionShows,
) -> RowAction {
    RowAction {
        control,
        label: label.to_owned(),
        picture,
        shows,
        destructive: false,
    }
}

pub fn row_key(note: NoteId) -> u64 {
    let hash = note
        .id()
        .to_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    hash.max(1)
}

pub(super) fn row_width_in(region_width: f32, theme: &Theme) -> f32 {
    f32::from(theme.sizes.list_side_inset).mul_add(-2.0, region_width)
}

pub(super) fn note_list_row(
    note: NoteId,
    preview: Option<&str>,
    second_line: String,
    deleted: bool,
) -> ListRow {
    ListRow {
        key: row_key(note),
        first_line: preview.unwrap_or(BLANK_NOTE_ROW).to_owned(),
        second_line: Some(second_line),
        actions: row_actions(deleted),
        swipe: (!deleted).then(|| RowSwipeAction {
            label: DELETE_NOTE.to_owned(),
            picture: TRASH,
        }),
    }
}

pub(super) fn found_rows(
    found: &[FoundNote],
    gone: &[NoteId],
    region_width: f32,
    theme: &Theme,
) -> Vec<NoteRow> {
    let width = row_width_in(region_width, theme);
    found
        .iter()
        .filter(|found| !gone.contains(&found.note))
        .map(|found| {
            NoteRow::new(
                note_list_row(
                    found.note,
                    found.preview.as_deref(),
                    found.snippet.clone(),
                    false,
                ),
                width,
                theme,
            )
        })
        .collect()
}
