use geometry::Point;

use super::{ScriptRun, joined};
use crate::drawn_items::SAME_PLACE_SLACK;
use crate::script::drawn_blocks::DrawnBlockTexts;
use crate::script::list_drag_steps::ListDragExpectation;
use crate::script::steps::BlockName;

impl ScriptRun {
    pub(super) fn check_list_drag(&self, expectation: &ListDragExpectation) -> Result<(), String> {
        match expectation {
            ListDragExpectation::BlocksDrawnAt(expected) => self.check_blocks_drawn_at(expected),
            ListDragExpectation::NamedBlockTop(block, expected) => {
                self.check_block_drawn_at(*block, *expected)
            }
            ListDragExpectation::LiftedItemDrawnAt(expected) => {
                self.check_lifted_item_drawn_at(*expected)
            }
        }
    }

    fn check_blocks_drawn_at(&self, expected: &[f32]) -> Result<(), String> {
        let expected_text = joined(expected.iter());
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected blocks drawn at {expected_text}, but no frame has been drawn"
            ));
        };
        let app = self.host.app();
        let texts = DrawnBlockTexts::of(frame);
        let drawn: Vec<f32> = app
            .blocks_drawn_at()
            .iter()
            .filter_map(|(block, recorded)| {
                texts
                    .corner_of(app, *block, *recorded)
                    .place()
                    .map(|corner| corner.y)
            })
            .collect();
        let within_a_hundredth = |one: &f32, other: &f32| (one - other).abs() < SAME_PLACE_SLACK;
        if drawn.len() == expected.len()
            && drawn
                .iter()
                .zip(expected)
                .all(|(one, other)| within_a_hundredth(one, other))
        {
            return Ok(());
        }
        let drawn: Vec<String> = drawn.iter().map(|y| to_hundredths(*y)).collect();
        Err(format!(
            "expected blocks drawn at {expected_text}, but the last frame drew them at {}",
            drawn.join(" ")
        ))
    }

    fn check_block_drawn_at(&self, block: BlockName, expected: f32) -> Result<(), String> {
        let expected_text = format!("{block} drawn at {}", to_hundredths(expected));
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {expected_text}, but no frame has been drawn"
            ));
        };
        let app = self.host.app();
        let drawn = app
            .blocks_drawn_at()
            .iter()
            .find(|(drawn, _)| self.names.name_of(*drawn) == Some(block))
            .and_then(|(drawn, recorded)| {
                DrawnBlockTexts::of(frame)
                    .corner_of(app, *drawn, *recorded)
                    .place()
            })
            .map(|corner| corner.y);
        match drawn {
            Some(y) if (y - expected).abs() < SAME_PLACE_SLACK => Ok(()),
            Some(y) => Err(format!(
                "expected {expected_text}, but the last frame drew it at {}",
                to_hundredths(y)
            )),
            None => Err(format!(
                "expected {expected_text}, but the last frame did not draw it"
            )),
        }
    }

    fn check_lifted_item_drawn_at(&self, expected: Option<Point>) -> Result<(), String> {
        let said = |place: Option<Point>| {
            place.map_or_else(
                || "no lifted item".to_owned(),
                |place| format!("the lifted item at {} {}", place.x, place.y),
            )
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {} drawn, but no frame has been drawn",
                said(expected)
            ));
        };
        let app = self.host.app();
        let drawn = app.lifted_item_drawn_at().and_then(|recorded| {
            let (lifted, _) = app
                .blocks_drawn_at()
                .into_iter()
                .find(|(_, drawn_at)| *drawn_at == recorded)?;
            DrawnBlockTexts::of(frame)
                .corner_of(app, lifted, recorded)
                .place()
        });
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

fn to_hundredths(y: f32) -> String {
    let written = format!("{y:.2}");
    written
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
