use std::collections::HashMap;
use std::ops::Range;

use geometry::{Point, Rect};
use host_contract::HostTime;
use notebook_drawing::{
    DrawnPart, NoteDatePaint, ViewportPicture, draw_note_dates, drawn_note_date_at,
    drawn_note_date_rect, lay_out_note_date,
};
use notebook_model::{BlockId, NoteId, NoteSummary, TimeZone};
use notebook_settings::{NoteDateShown, SettingsInEffect};
use notebook_view::NotebookView;

use super::NotebookShell;
use super::settings_in_effect::ShellSettings;
use super::sidebars::ShownSidebars;

impl NotebookShell {
    pub(super) fn lay_out_note_dates(&mut self, stretch: &Range<u64>) {
        let mut before = std::mem::take(&mut self.notebook_view_drawing.note_dates);
        let (Some(state), Some(view)) = (self.host_state.as_ref(), self.view.as_ref()) else {
            return;
        };
        let environment = self.text_layout_environment(state);
        let words_of_notes: Vec<(NoteId, String)> = view
            .note_dates_in(stretch)
            .into_iter()
            .filter_map(|(note, _)| {
                let summary = self.notes().iter().find(|summary| summary.id == note)?;
                Some((note, self.words_of_note_date(summary)?))
            })
            .collect();
        let mut note_dates = HashMap::new();
        for (note, words) in words_of_notes {
            let kept = before
                .remove(&note)
                .filter(|laid_out| laid_out.is_of(&words, environment));
            let laid_out = kept.or_else(|| lay_out_note_date(&mut self.fonts, words, environment));
            note_dates.extend(laid_out.map(|laid_out| (note, laid_out)));
        }
        self.notebook_view_drawing.note_dates = note_dates;
    }

    fn words_of_note_date(&self, summary: &NoteSummary) -> Option<String> {
        self.note_date_wording()?.words(summary)
    }

    pub(super) fn note_date_wording(&self) -> Option<NoteDateWording<'_>> {
        NoteDateWording::of(&self.sidebars, &self.settings)
    }

    pub(super) fn note_dates_show(&self) -> bool {
        self.note_date_wording().is_some_and(NoteDateWording::shows)
    }

    pub(crate) fn today_at(&self, time: HostTime) -> i32 {
        self.sidebars.time_zone.day_of(self.wall_time(time))
    }

    pub(super) fn note_date_parts(
        &self,
        view: &NotebookView,
        picture: ViewportPicture,
        stretch: &Range<u64>,
    ) -> Vec<DrawnPart> {
        let Some(settings) = self.settings_in_effect() else {
            return Vec::new();
        };
        let selection = self.selection();
        let run = self.library.loaded_run();
        let is_selected = |note: &NoteId| {
            let first_block = run.blocks_of(*note).next();
            selection
                .zip(first_block)
                .is_some_and(|(selection, first)| {
                    selection.holds_note_date_above(first.block.id(), |block| {
                        self.library.place_of(block)
                    })
                })
        };
        let selected = view
            .note_dates_in(stretch)
            .into_iter()
            .map(|(note, _)| note)
            .filter(is_selected)
            .collect();
        draw_note_dates(
            view,
            &self.notebook_view_drawing.note_dates,
            picture,
            NoteDatePaint {
                opacity: settings.note_date_opacity,
                selected: &selected,
            },
            stretch,
        )
    }

    pub(super) fn a_note_date_lies_at(&self, point: Point) -> bool {
        let (Some(state), Some(view)) = (self.host_state.as_ref(), self.view.as_ref()) else {
            return false;
        };
        drawn_note_date_at(
            view,
            &self.notebook_view_drawing.note_dates,
            self.bounced_picture(state),
            point,
        )
        .is_some()
    }

    pub(super) fn note_date_rect_above(&self, first_block: BlockId) -> Option<Rect> {
        drawn_note_date_rect(
            self.view.as_ref()?,
            &self.notebook_view_drawing.note_dates,
            self.bounced_picture(self.host_state.as_ref()?),
            self.library.loaded_note_block(first_block)?.note,
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct NoteDateWording<'a> {
    settings: &'a SettingsInEffect,
    time_zone: &'a TimeZone,
}

impl<'a> NoteDateWording<'a> {
    pub(super) fn of(sidebars: &'a ShownSidebars, settings: &'a ShellSettings) -> Option<Self> {
        Some(Self {
            settings: settings.in_effect()?,
            time_zone: &sidebars.time_zone,
        })
    }

    fn shows(self) -> bool {
        self.settings.note_date_shown != NoteDateShown::None
    }

    pub(super) fn words(self, summary: &NoteSummary) -> Option<String> {
        let day = match self.settings.note_date_shown {
            NoteDateShown::None => return None,
            NoteDateShown::Written => summary
                .written
                .unwrap_or_else(|| self.time_zone.day_of(summary.created)),
            NoteDateShown::Modified => self.time_zone.day_of(summary.modified),
        };
        Some(self.settings.note_date_format.words(day))
    }
}
