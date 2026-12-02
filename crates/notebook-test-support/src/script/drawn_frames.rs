use notebook_app::{DrawnPlaces, NotebookApp};

use crate::script::steps::{Expectation, ReadStep, Step};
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

fn read_block_tops(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::BlockTops(Vec::new())));
    }
    let mut block_tops = vec![values.number("a block top")?];
    while !values.rest_is_empty() {
        block_tops.push(values.number("a block top")?);
    }
    Ok(Step::Expect(Expectation::BlockTops(block_tops)))
}

fn read_list_numbers(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::ListNumbers(Vec::new())));
    }
    let mut list_numbers = vec![values.number("a list number")?];
    while !values.rest_is_empty() {
        list_numbers.push(values.number("a list number")?);
    }
    Ok(Step::Expect(Expectation::ListNumbers(list_numbers)))
}

fn read_device_pixels(values: &mut Values) -> Result<Step, String> {
    values.exactly("at")?;
    let x = values.number("an x in device pixels")?;
    let y = values.number("a y in device pixels")?;
    let mut colours = vec![device_colour(values)?];
    while !values.rest_is_empty() {
        values.exactly(",")?;
        colours.push(device_colour(values)?);
    }
    Ok(Step::Expect(Expectation::DevicePixels { x, y, colours }))
}

fn device_colour(values: &mut Values) -> Result<[u8; 3], String> {
    Ok([
        values.number("a red from 0 to 255")?,
        values.number("a green from 0 to 255")?,
        values.number("a blue from 0 to 255")?,
    ])
}

fn read_paper_in_place_of_blocks(values: &mut Values) -> Result<Step, String> {
    let pixels = values.number("a whole number of pixels")?;
    values.exactly("pixels")?;
    Ok(Step::Expect(Expectation::PaperInPlaceOfBlocks(pixels)))
}

/// The steps about what the last frame drew of the blocks, read beside the others.
pub const DRAWN_STEPS: &[(&str, ReadStep)] = &[
    ("expect block tops", read_block_tops),
    ("expect blocks drawn", |_| {
        Ok(Step::Expect(Expectation::BlocksDrawn))
    }),
    ("expect list numbers", read_list_numbers),
    ("expect drawing again gives the same frame", |_| {
        Ok(Step::Expect(Expectation::SameFrameDrawnAgain))
    }),
    ("expect device pixels", read_device_pixels),
    (
        "expect paper in place of blocks",
        read_paper_in_place_of_blocks,
    ),
];
