use geometry::Point;
use host_contract::{EventOutcome, HostRequest, HostTime};
use notebook_model::{Selection, TextPosition};

use super::NotebookApp;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PointerSelecting {
    anchor: TextPosition,
    pointer: Point,
}

impl NotebookApp {
    pub(super) fn start_selecting(&mut self, point: Point, time: HostTime) -> EventOutcome {
        let Some(position) = self
            .placing_caret()
            .and_then(|placing| placing.text_position_at(point))
        else {
            return EventOutcome::Ignored;
        };
        self.selection = Some(Selection::caret(position));
        self.pointer_selecting = Some(PointerSelecting {
            anchor: position,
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
        let anchor = selecting.anchor;
        let Some(head) = self
            .placing_caret()
            .and_then(|placing| placing.text_position_at(point))
        else {
            return true;
        };
        let selection = Selection { anchor, head };
        if self.selection.replace(selection) != Some(selection) {
            self.requests.push(HostRequest::Frame);
        }
        true
    }

    pub(super) fn stop_selecting(&mut self) {
        self.pointer_selecting = None;
    }
}
