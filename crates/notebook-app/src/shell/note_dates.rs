use std::collections::HashMap;

use drawing::DisplayList;
use geometry::Point;
use host_contract::PointerPhase;
use notebook_drawing::{
    ViewportPicture, draw_note_dates, drawn_note_date_lies_at, lay_out_note_date,
};
use notebook_model::{NoteId, NoteSummary};
use notebook_settings::NoteDateShown;

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn lay_out_note_dates(&mut self) {
        let mut before = std::mem::take(&mut self.notebook_view_drawing.note_dates);
        let (Some(state), Some(view)) = (self.host_state.as_ref(), self.view.as_ref()) else {
            return;
        };
        let environment = self.text_layout_environment(state);
        let words_of_notes: Vec<(NoteId, String)> = view
            .note_dates_in_viewport()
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
        let zone = &self.sidebars.time_zone;
        let settings = self.settings_in_effect()?;
        let day = match settings.note_date_shown {
            NoteDateShown::None => return None,
            NoteDateShown::Written => summary
                .written
                .unwrap_or_else(|| zone.day_of(summary.created)),
            NoteDateShown::Modified => zone.day_of(summary.modified),
        };
        Some(settings.note_date_format.words(day))
    }

    /// Today in the person's time zone, as days since the Unix epoch.
    pub(crate) fn today(&self) -> i32 {
        self.sidebars
            .time_zone
            .day_of(self.wall_time(self.last_event_time))
    }

    pub(super) fn draw_note_dates(&self, picture: ViewportPicture, display_list: &mut DisplayList) {
        let (Some(view), Some(settings)) = (self.view.as_ref(), self.settings_in_effect()) else {
            return;
        };
        draw_note_dates(
            view,
            &self.notebook_view_drawing.note_dates,
            picture,
            settings.note_date_opacity,
            display_list,
        );
    }

    pub(super) fn presses_a_note_date(&self, phase: PointerPhase, point: Point) -> bool {
        phase == PointerPhase::Down && self.a_note_date_lies_at(point)
    }

    pub(super) fn a_note_date_lies_at(&self, point: Point) -> bool {
        let (Some(state), Some(view)) = (self.host_state.as_ref(), self.view.as_ref()) else {
            return false;
        };
        drawn_note_date_lies_at(
            view,
            &self.notebook_view_drawing.note_dates,
            self.bounced_picture(state),
            point,
        )
    }
}
