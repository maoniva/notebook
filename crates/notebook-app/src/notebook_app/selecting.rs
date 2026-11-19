use std::ops::Range;

use geometry::Point;
use host_contract::{EventOutcome, HostRequest, HostTime, ModifierKey, Modifiers};
use notebook_editor::SelectingBy;
use notebook_model::{Selection, TextPosition};

use super::NotebookApp;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PointerSelecting {
    first_unit: Range<TextPosition>,
    by: SelectingBy,
    pointer: Point,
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
        });
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        EventOutcome::Handled
    }

    pub(super) fn drag_selection(&mut self, point: Point) -> bool {
        let Some(selecting) = self.pointer_selecting.as_mut() else {
            return false;
        };
        selecting.pointer = point;
        let selecting = selecting.clone();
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
            return true;
        };
        if self.selection.replace(selection) != Some(selection) {
            self.requests.push(HostRequest::Frame);
        }
        true
    }

    pub(super) fn stop_selecting(&mut self) {
        self.pointer_selecting = None;
    }
}
