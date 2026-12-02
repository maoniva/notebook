use super::{ScriptRun, joined};

impl ScriptRun {
    pub(super) fn check_same_frame_drawn_again(&mut self) -> Result<(), String> {
        let said = "expected drawing again to give the same frame";
        let before = self
            .host
            .last_frame_image()
            .map_err(|why| format!("{said}, but {why}"))?
            .ok_or_else(|| format!("{said}, but no frame has been drawn"))?;
        self.host.force_frame()?;
        self.note_frame_drawn();
        let again = self
            .host
            .last_frame_image()
            .map_err(|why| format!("{said}, but {why}"))?
            .ok_or_else(|| format!("{said}, but the host kept no frame"))?;
        if (before.width(), before.height()) != (again.width(), again.height()) {
            return Err(format!(
                "{said}, but the first was {} by {} and the second is {} by {}",
                before.width(),
                before.height(),
                again.width(),
                again.height()
            ));
        }
        let differing_pixels = before
            .premultiplied_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(again.premultiplied_rgba().as_chunks::<4>().0)
            .filter(|(first, second)| first != second)
            .count();
        if differing_pixels == 0 {
            return Ok(());
        }
        Err(format!("{said}, but {differing_pixels} pixels differ"))
    }

    pub(super) fn check_paper_drawn(&self, expected: u32) -> Result<(), String> {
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

    pub(super) fn check_blocks_drawn(&self) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err("expected blocks drawn, but no frame has been drawn".to_owned());
        }
        if self.host.app().drawn_blocks().is_empty() {
            return Err("expected blocks drawn, but the last frame drew none".to_owned());
        }
        Ok(())
    }

    pub(super) fn check_block_tops(&self, expected: &[u64]) -> Result<(), String> {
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
