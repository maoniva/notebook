use std::ops::Range;

use geometry::{Point, pixels_from_whole};
use host_contract::{EventOutcome, HostRequest, HostTime, ModifierKey, Modifiers};
use notebook_editor::{DragScrolling, SelectingBy};
use notebook_model::{Selection, TextPosition};

use super::NotebookApp;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PointerSelecting {
    first_unit: Range<TextPosition>,
    by: SelectingBy,
    pointer: Point,
    scrolling: DragScrolling,
}

impl NotebookApp {
    pub(super) fn start_selecting(
        &mut self,
        point: Point,
        modifiers: Modifiers,
        time: HostTime,
    ) -> EventOutcome {
        let Some(state) = self.host_state else {
            return EventOutcome::Ignored;
        };
        let extending = self
            .selection
            .filter(|_| modifiers.contains(ModifierKey::Shift));
        let by = if extending.is_some() {
            self.click_counting.forget();
            SelectingBy::Character
        } else {
            self.click_counting
                .press(point, time, state.preferences.double_click_interval)
        };
        let Some(unit) = self
            .placing_caret()
            .and_then(|placing| placing.text_unit_at(point, by))
        else {
            return EventOutcome::Ignored;
        };
        let first_unit = extending.map_or(unit.clone(), |selection| {
            selection.anchor..selection.anchor
        });
        self.selection = Some(extending.map_or(
            Selection {
                anchor: unit.start,
                head: unit.end,
            },
            |selection| Selection {
                anchor: selection.anchor,
                head: unit.start,
            },
        ));
        self.pointer_selecting = Some(PointerSelecting {
            first_unit,
            by,
            pointer: point,
            scrolling: DragScrolling::default(),
        });
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        EventOutcome::Handled
    }

    pub(super) fn drag_selection(&mut self, point: Point, time: HostTime) -> bool {
        let Some(selecting) = self.pointer_selecting.as_mut() else {
            return false;
        };
        selecting.pointer = point;
        self.scroll_while_selecting(time);
        self.follow_pointer_with_selection_head();
        true
    }

    pub(super) fn scroll_while_selecting(&mut self, time: HostTime) {
        let viewport_height = self.viewport_height();
        let (Some(selecting), Some(view)) = (self.pointer_selecting.as_mut(), self.view.as_mut())
        else {
            return;
        };
        let viewport_offset_before = view.viewport_offset();
        let distance_past = distance_past_viewport(selecting.pointer.y, viewport_height);
        if selecting.scrolling.follow(view, distance_past, time) {
            self.requests.push(HostRequest::Frame);
        }
        if view.viewport_offset() != viewport_offset_before {
            self.revealing = true;
        }
    }

    pub(super) fn follow_pointer_with_selection_head(&mut self) {
        let Some(selecting) = self.pointer_selecting.clone() else {
            return;
        };
        let bottom = whole_pixels_as_f32(self.viewport_height().saturating_sub(1));
        let point = Point::new(selecting.pointer.x, selecting.pointer.y.clamp(0.0, bottom));
        let Some(selection) = self
            .placing_caret()
            .and_then(|placing| {
                let unit = placing.text_unit_at(point, selecting.by)?;
                let first = selecting.first_unit;
                Some(if placing.comes_before(unit.start, first.start) {
                    Selection {
                        anchor: first.end,
                        head: unit.start,
                    }
                } else {
                    Selection {
                        anchor: first.start,
                        head: unit.end,
                    }
                })
            })
        else {
            return;
        };
        if self.selection.replace(selection) != Some(selection) {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn stop_selecting(&mut self) {
        self.pointer_selecting = None;
    }
}

fn distance_past_viewport(y: f32, viewport_height: u32) -> f32 {
    let bottom = whole_pixels_as_f32(viewport_height);
    if y < 0.0 {
        y
    } else if y > bottom {
        y - bottom
    } else {
        0.0
    }
}

fn whole_pixels_as_f32(pixels: u32) -> f32 {
    pixels_from_whole(i32::try_from(pixels).unwrap_or(i32::MAX))
}
