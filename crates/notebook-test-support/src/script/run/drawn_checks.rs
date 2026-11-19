use crate::script::steps::Step;

use super::{ScriptRun, joined};

impl ScriptRun {
    pub(super) fn check_drawn_blocks(&self, step: &Step) -> Result<(), String> {
        match step {
            Step::ExpectBlockTops(expected) => self.check_block_tops(expected),
            _ => self.check_blocks_drawn(),
        }
    }

    pub(super) fn check_paper_in_place_of_blocks(&self, expected: u32) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected paper in place of blocks {expected} pixels, but no frame has been drawn"
            ));
        }
        let drawn = self.host.app().drawn_paper_in_place_of_blocks();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected paper in place of blocks {expected} pixels, but the last frame drew {drawn}"
        ))
    }

    fn check_blocks_drawn(&self) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err("expected blocks drawn, but no frame has been drawn".to_owned());
        }
        if self.host.app().drawn_blocks().is_empty() {
            return Err("expected blocks drawn, but the last frame drew none".to_owned());
        }
        Ok(())
    }

    fn check_block_tops(&self, expected: &[u64]) -> Result<(), String> {
        let expected_text = joined(expected.iter());
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected the block tops {expected_text}, but no frame has been drawn"
            ));
        }
        let drawn: Vec<u64> = self
            .host
            .app()
            .drawn_blocks()
            .iter()
            .map(|placed| placed.block_top)
            .collect();
        if drawn == expected {
            return Ok(());
        }
        let drawn_text = if drawn.is_empty() {
            "no blocks".to_owned()
        } else {
            joined(drawn.iter())
        };
        Err(format!(
            "expected the block tops {expected_text}, but the last frame drew {drawn_text}"
        ))
    }

    pub(super) fn check_list_numbers(&self, expected: &[u32]) -> Result<(), String> {
        let shown = |numbers: &[u32]| {
            if numbers.is_empty() {
                "none".to_owned()
            } else {
                joined(numbers.iter())
            }
        };
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected the list numbers {}, but no frame has been drawn",
                shown(expected)
            ));
        }
        let drawn = self.host.app().drawn_list_numbers();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected the list numbers {}, but the last frame drew {}",
            shown(expected),
            shown(&drawn)
        ))
    }
}
