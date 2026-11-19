use notebook_app::{DrawnPlaces, NotebookApp};

use crate::script::steps::Step;
use crate::script::words::Values;

/// The last two frames a script saw drawn, as much of them as `expect no drift` compares.
#[derive(Default)]
pub struct DrawnFrames {
    before_last: Option<DrawnPlaces>,
    last: Option<DrawnPlaces>,
}

impl DrawnFrames {
    /// Notes the frame `app` has just drawn.
    pub fn note(&mut self, app: &NotebookApp) {
        self.before_last = self.last.replace(DrawnPlaces::of(app));
    }

    /// Checks that every block drawn in both of the last two frames moved on screen by exactly how far scrolling
    /// moved the viewport between them.
    pub fn check_no_drift(&self) -> Result<(), String> {
        let (Some(before), Some(last)) = (&self.before_last, &self.last) else {
            return Err("expected no drift, but fewer than two frames have been drawn".to_owned());
        };
        let Some(drift) = last.drift_since(before).first().copied() else {
            return Ok(());
        };
        Err(format!(
            "expected no drift, but block {} of the last frame moved {} pixels {} on screen while scrolling moved \
             the viewport {} pixels {}",
            drift.block_number,
            drift.moved_up.unsigned_abs(),
            if drift.moved_up < 0 { "down" } else { "up" },
            drift.scrolled.unsigned_abs(),
            if drift.scrolled < 0 { "up" } else { "down" },
        ))
    }
}

pub fn read_block_tops(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::ExpectBlockTops(Vec::new()));
    }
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
