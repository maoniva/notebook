use std::collections::HashMap;
use std::sync::atomic::Ordering;

use notebook_model::{NoteOrder, NoteSummary, Time, TimeZone};

use super::NoteList;
use super::note_row::{NoteRow, ROWS_REVISIONS, note_list_row, row_width_in};
use crate::note_list_rows::NoteListRows;
use crate::row_date::row_date_in_order;

#[derive(Clone, Debug, PartialEq)]
struct RowsLook {
    note_order: NoteOrder,
    time_zone: TimeZone,
    day: i32,
    width: f32,
    deleted: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct RowsGiven {
    look: Option<RowsLook>,
    notes: Vec<NoteSummary>,
    worked_out: u64,
}

impl RowsGiven {
    pub(super) const fn worked_out(&self) -> u64 {
        self.worked_out
    }

    pub(super) fn forget(&mut self) {
        self.look = None;
        self.notes.clear();
    }

    fn are_of_the_notes_of(&self, rows: NoteListRows<'_>) -> bool {
        self.notes.len() == rows.len()
            && self
                .notes
                .iter()
                .enumerate()
                .all(|(index, note)| rows.summary(index).is_some_and(|row| row.id == note.id))
    }
}

impl NoteList {
    pub(super) fn work_out_rows(
        &mut self,
        rows: NoteListRows<'_>,
        note_order: NoteOrder,
        now: Time,
        time_zone: &TimeZone,
    ) {
        let look = RowsLook {
            note_order,
            time_zone: time_zone.clone(),
            day: time_zone.day_of(now),
            width: self.region_and_rooms().map_or(0.0, |(region, _)| {
                row_width_in(region.size.width, &self.theme)
            }),
            deleted: rows.are_deleted(),
        };
        let changed = if self.rows_given.look.as_ref() == Some(&look)
            && self.rows_given.are_of_the_notes_of(rows)
        {
            self.work_out_rows_of_changed_notes(rows, &look, now)
        } else {
            self.work_out_every_row(rows, &look, now)
        };
        self.rows_given.look = Some(look);
        if changed {
            self.rows_revision = ROWS_REVISIONS.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn row_of(&mut self, note: &NoteSummary, look: &RowsLook, now: Time) -> NoteRow {
        self.rows_given.worked_out += 1;
        let second_line = row_date_in_order(note, look.note_order, now, &look.time_zone);
        NoteRow::new(
            note_list_row(note.id, note.preview.as_deref(), second_line, look.deleted),
            look.width,
            &self.theme,
        )
    }

    fn work_out_rows_of_changed_notes(
        &mut self,
        rows: NoteListRows<'_>,
        look: &RowsLook,
        now: Time,
    ) -> bool {
        let mut any_new = false;
        for index in 0..self.rows_given.notes.len() {
            let Some(note) = rows
                .summary(index)
                .filter(|note| **note != self.rows_given.notes[index])
            else {
                continue;
            };
            let row = self.row_of(note, look, now);
            if row != self.rows[index] {
                if self.rows[index].lines_laid_out() {
                    row.lay_out_lines();
                }
                self.rows[index] = row;
                any_new = true;
            }
            self.rows_given.notes[index].clone_from(note);
        }
        any_new
    }

    fn work_out_every_row(&mut self, rows: NoteListRows<'_>, look: &RowsLook, now: Time) -> bool {
        let before = std::mem::take(&mut self.rows);
        let keys_before: Vec<u64> = before.iter().map(|row| row.row.key).collect();
        let mut kept: HashMap<u64, NoteRow> =
            before.into_iter().map(|row| (row.row.key, row)).collect();
        let notes: Vec<NoteSummary> = (0..rows.len())
            .filter_map(|index| rows.summary(index).cloned())
            .collect();
        let mut any_new = false;
        for note in &notes {
            let row = self.row_of(note, look, now);
            let row = match kept.remove(&row.row.key) {
                Some(kept) if kept == row => kept,
                kept => {
                    if kept.is_some_and(|kept| kept.lines_laid_out()) {
                        row.lay_out_lines();
                    }
                    any_new = true;
                    row
                }
            };
            self.rows.push(row);
        }
        self.rows_given.notes = notes;
        any_new || !self.rows.iter().map(|row| row.row.key).eq(keys_before)
    }
}
