use std::collections::HashMap;

use drawing::DisplayList;
use geometry::{Point, pixels_from_whole};
use host_contract::PointerPhase;
use notebook_drawing::{ViewportPicture, draw_note_dates, lay_out_note_date, screen_y_anywhere};
use notebook_model::{NoteId, NoteSummary, note_date_words};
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
        let day = match self.settings_in_effect()?.note_date_shown {
            NoteDateShown::None => return None,
            NoteDateShown::Written => summary
                .written
                .unwrap_or_else(|| zone.day_of(summary.created)),
            NoteDateShown::Modified => zone.day_of(summary.modified),
        };
        Some(note_date_words(day))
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
        if self.notebook_view_drawing.note_dates.is_empty() {
            return false;
        }
        let picture = self.bounced_picture(state);
        view.note_dates_in_viewport()
            .into_iter()
            .any(|(note, top)| {
                let laid_out = self.notebook_view_drawing.note_dates.get(&note);
                let y = screen_y_anywhere(view, picture, top);
                laid_out.zip(y).is_some_and(|(note_date, y)| {
                    note_date.holds(Point::new(
                        point.x - pixels_from_whole(picture.text_left),
                        point.y - y,
                    ))
                })
            })
    }
}
