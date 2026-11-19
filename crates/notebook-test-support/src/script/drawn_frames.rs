use notebook_app::NotebookApp;
use notebook_model::BlockId;

use crate::script::steps::Step;
use crate::script::words::Values;

/// The last two frames a script saw drawn, as much of them as `expect no drift` compares.
#[derive(Default)]
pub struct DrawnFrames {
    before_last: Option<DrawnFrame>,
    last: Option<DrawnFrame>,
}

struct DrawnFrame {
    places_on_screen: Vec<(BlockId, i64)>,
    scrolled_distance: i64,
}

impl DrawnFrames {
    /// Notes the frame `app` has just drawn.
    pub fn note(&mut self, app: &NotebookApp) {
        let viewport_offset = app.viewport_offset().unwrap_or(0);
        let frame = DrawnFrame {
            places_on_screen: app
                .drawn_blocks()
                .iter()
                .map(|placed| {
                    let place = i128::from(placed.block_top) - i128::from(viewport_offset);
                    (placed.block, i64::try_from(place).unwrap_or(i64::MAX))
                })
                .collect(),
            scrolled_distance: app.drawn_scrolled_distance(),
        };
        self.before_last = self.last.replace(frame);
    }

    /// Checks that every block drawn in both of the last two frames moved on screen by exactly how far scrolling
    /// moved the viewport between them.
    pub fn check_no_drift(&self) -> Result<(), String> {
        let (Some(before), Some(last)) = (&self.before_last, &self.last) else {
            return Err("expected no drift, but fewer than two frames have been drawn".to_owned());
        };
        let scrolled = last.scrolled_distance - before.scrolled_distance;
        for (index, (block, place)) in (1..).zip(&last.places_on_screen) {
            let Some((_, place_before)) = before
                .places_on_screen
                .iter()
                .find(|(block_before, _)| block_before == block)
            else {
                continue;
            };
            let moved_up = place_before - place;
            if moved_up != scrolled {
                return Err(format!(
                    "expected no drift, but block {index} of the last frame moved {} pixels {} on screen while \
                     scrolling moved the viewport {} pixels {}",
                    moved_up.unsigned_abs(),
                    if moved_up < 0 { "down" } else { "up" },
                    scrolled.unsigned_abs(),
                    if scrolled < 0 { "up" } else { "down" },
                ));
            }
        }
        Ok(())
    }
}

pub fn read_block_tops(values: &mut Values) -> Result<Step, String> {
    let mut block_tops = vec![values.number("a block top")?];
    while !values.rest_is_empty() {
        block_tops.push(values.number("a block top")?);
    }
    Ok(Step::ExpectBlockTops(block_tops))
}

pub fn read_list_numbers(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::ExpectListNumbers(Vec::new()));
    }
    let mut list_numbers = vec![values.number("a list number")?];
    while !values.rest_is_empty() {
        list_numbers.push(values.number("a list number")?);
    }
    Ok(Step::ExpectListNumbers(list_numbers))
}
