use geometry::Point;

use super::{ScriptRun, joined};
use crate::script::list_drag_steps::ListDragExpectation;

impl ScriptRun {
    pub(super) fn check_list_drag(&self, expectation: &ListDragExpectation) -> Result<(), String> {
        match expectation {
            ListDragExpectation::BlocksDrawnAt(expected) => self.check_blocks_drawn_at(expected),
            ListDragExpectation::LiftedItemDrawnAt(expected) => {
                self.check_lifted_item_drawn_at(*expected)
            }
        }
    }

    fn check_blocks_drawn_at(&self, expected: &[i64]) -> Result<(), String> {
        let expected_text = joined(expected.iter());
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected blocks drawn at {expected_text}, but no frame has been drawn"
            ));
        }
        let drawn: Vec<String> = self
            .host
            .app()
            .blocks_drawn_at()
            .iter()
            .map(|(_, left_top)| left_top.y.to_string())
            .collect();
        let expected: Vec<String> = expected.iter().map(ToString::to_string).collect();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected blocks drawn at {expected_text}, but the last frame drew them at {}",
            drawn.join(" ")
        ))
    }

    fn check_lifted_item_drawn_at(&self, expected: Option<Point>) -> Result<(), String> {
        let said = |place: Option<Point>| {
            place.map_or_else(
                || "no lifted item".to_owned(),
                |place| format!("the lifted item at {} {}", place.x, place.y),
            )
        };
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected {} drawn, but no frame has been drawn",
                said(expected)
            ));
        }
        let drawn = self.host.app().lifted_item_drawn_at();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {} drawn, but the last frame drew {}",
            said(expected),
            said(drawn)
        ))
    }
}
