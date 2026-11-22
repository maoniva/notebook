use std::ops::Range;
use std::time::Duration;

use geometry::{Point, Rect, pixels_from_f64};
use host_contract::HostTime;

use super::Row;
use super::bar_drawing::inset;
use crate::{ButtonShape, Easing, Theme};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SegmentChoice {
    chosen: Option<usize>,
    slide: Option<Slide>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Slide {
    from: f64,
    started: HostTime,
}

impl Row {
    /// Moves the row's animations on to `time`, the time of the frame about to be drawn: the slides of its segmented
    /// controls' raised fills, and the time a slide that starts now starts at.
    pub fn advance(&mut self, time: HostTime) {
        self.now = time;
        let theme = self.theme;
        for choice in &mut self.segment_choices {
            if choice
                .slide
                .is_some_and(|slide| slide_progress(slide, time, &theme) >= 1.0)
            {
                choice.slide = None;
            }
        }
    }

    /// Slides the raised fill of each segmented control whose chosen segment, the one shown on, changed since the
    /// last call, from where it is drawn now to the new one, starting at the time the row was last advanced to, over
    /// the theme's [`Theme::segment_slide_millis`], easing out as a cubic. A control with no segment on before, or none
    /// now, slides nothing.
    pub fn slide_segment_choices(&mut self) {
        let runs = self.segment_runs();
        self.segment_choices
            .resize(runs.len(), SegmentChoice::default());
        for (choice_index, run) in runs.iter().enumerate() {
            let chosen = self.chosen_in(run);
            let choice = self.segment_choices[choice_index];
            let slide = match (choice.chosen, chosen) {
                (Some(before), Some(now)) if before != now => Some(Slide {
                    from: self.drawn_choice(choice),
                    started: self.now,
                }),
                (_, None) => None,
                _ => choice.slide,
            };
            self.segment_choices[choice_index] = SegmentChoice { chosen, slide };
        }
    }

    /// Forgets which segments were chosen, so that the next [`Self::slide_segment_choices`] puts each raised fill at
    /// its chosen segment at once, as when the row is shown afresh.
    pub fn forget_segment_choices(&mut self) {
        self.segment_choices.clear();
    }

    /// Whether nothing of the row moves with time: no raised fill is sliding at the time it was last advanced to.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.segment_choices.iter().all(|choice| {
            choice
                .slide
                .is_none_or(|slide| slide_progress(slide, self.now, &self.theme) >= 1.0)
        })
    }

    /// Where the raised fill of each segmented control that has a segment on is drawn now, from the leading end.
    #[must_use]
    pub fn segment_choice_rects(&self) -> Vec<Rect> {
        self.segment_runs()
            .iter()
            .enumerate()
            .filter_map(|(choice_index, run)| self.raised_rect(choice_index, run))
            .collect()
    }

    pub(super) fn segment_runs(&self) -> Vec<Range<usize>> {
        let mut runs: Vec<Range<usize>> = Vec::new();
        for index in 0..self.control_count() {
            if self
                .button(index)
                .is_none_or(|button| button.shape != ButtonShape::Segment)
            {
                continue;
            }
            match runs.last_mut() {
                Some(run) if run.end == index => run.end = index + 1,
                _ => runs.push(index..index + 1),
            }
        }
        runs
    }

    pub(super) fn raised_rect(&self, choice_index: usize, run: &Range<usize>) -> Option<Rect> {
        let chosen = self.chosen_in(run)?;
        let choice = self
            .segment_choices
            .get(choice_index)
            .copied()
            .filter(|choice| choice.chosen == Some(chosen))
            .unwrap_or(SegmentChoice {
                chosen: Some(chosen),
                slide: None,
            });
        let place = self.drawn_choice(choice);
        let first = self.raised_rect_of(run.start)?;
        let next = self.raised_rect_of(run.start + 1).unwrap_or(first);
        let step = f64::from(next.origin.x - first.origin.x);
        Some(Rect::new(
            Point::new(
                first.origin.x + pixels_from_f64(step * place),
                first.origin.y,
            ),
            first.size,
        ))
    }

    fn raised_rect_of(&self, index: usize) -> Option<Rect> {
        let theme = &self.theme;
        self.segment_rect(theme, index)
            .map(|segment| inset(segment, f32::from(theme.sizes.segment_on_inset)))
    }

    fn chosen_in(&self, run: &Range<usize>) -> Option<usize> {
        run.clone()
            .position(|index| self.button(index).is_some_and(|button| button.on))
    }

    fn drawn_choice(&self, choice: SegmentChoice) -> f64 {
        let Some(chosen) = choice.chosen else {
            return 0.0;
        };
        let to = f64::from(u32::try_from(chosen).unwrap_or(u32::MAX));
        choice.slide.map_or(to, |slide| {
            let moved = Easing::CubicOut.at(slide_progress(slide, self.now, &self.theme));
            moved.mul_add(to - slide.from, slide.from)
        })
    }
}

fn slide_progress(slide: Slide, time: HostTime, theme: &Theme) -> f64 {
    let whole = Duration::from_millis(u64::from(theme.segment_slide_millis));
    if whole.is_zero() {
        return 1.0;
    }
    time.0.saturating_sub(slide.started.0).as_secs_f64() / whole.as_secs_f64()
}
