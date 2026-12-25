use host_contract::Frame;
use notebook_app::NotebookApp;

use crate::script::drawn_blocks::DrawnBlockTexts;
use crate::script::expectations::ExpectedNoteDate;
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::{Values, point};

/// The last two frames a script saw drawn, as much of them as `expect no drift` compares.
#[derive(Default)]
pub struct DrawnFrames {
    before_last: Option<BlocksOnScreen>,
    last: Option<BlocksOnScreen>,
}

struct BlocksOnScreen {
    text_tops: Vec<(u128, f32)>,
    moved_up: i64,
}

impl BlocksOnScreen {
    fn of(frame: &Frame, app: &NotebookApp) -> Self {
        let mut text_tops: Vec<(u128, f32)> = DrawnBlockTexts::of(frame)
            .texts()
            .iter()
            .map(|drawn| (drawn.label, drawn.text_corner.y))
            .collect();
        text_tops.sort_by(|(_, one), (_, other)| one.total_cmp(other));
        Self {
            text_tops,
            moved_up: app.drawn_scrolled_distance() + i64::from(app.drawn_bounce()),
        }
    }
}

impl DrawnFrames {
    /// Notes `frame`, which `app` has just drawn.
    pub fn note(&mut self, frame: Option<&Frame>, app: &NotebookApp) {
        let noted = frame.map(|frame| BlocksOnScreen::of(frame, app));
        self.before_last = std::mem::replace(&mut self.last, noted);
    }

    /// Checks that the glyphs of every block drawn in both of the last two frames moved on screen by how far
    /// scrolling moved the viewport between them, to within a pixel, as a scroller's fraction of a pixel moves them.
    pub fn check_no_drift(&self) -> Result<(), String> {
        let (Some(before), Some(last)) = (&self.before_last, &self.last) else {
            return Err("expected no drift, but fewer than two frames have been drawn".to_owned());
        };
        let scrolled = last.moved_up - before.moved_up;
        let scrolled_pixels = geometry::pixels_from_whole_i64(scrolled);
        let drift = (1..)
            .zip(&last.text_tops)
            .find_map(|(block_number, (label, top))| {
                let (_, top_before) = before
                    .text_tops
                    .iter()
                    .find(|(label_before, _)| label_before == label)?;
                let moved_up = top_before - top;
                ((moved_up - scrolled_pixels).abs() >= 1.0).then_some((block_number, moved_up))
            });
        let Some((block_number, moved_up)) = drift else {
            return Ok(());
        };
        Err(format!(
            "expected no drift, but block {block_number} of the last frame moved {} pixels {} on screen while \
             scrolling moved the viewport {} pixels {}",
            hundredths(moved_up.abs()),
            if moved_up < 0.0 { "down" } else { "up" },
            scrolled.unsigned_abs(),
            if scrolled < 0 { "up" } else { "down" },
        ))
    }
}

fn hundredths(pixels: f32) -> String {
    let written = format!("{pixels:.2}");
    written
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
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

fn read_note_dates(values: &mut Values) -> Result<Step, String> {
    let mut note_dates = vec![read_note_date(values)?];
    while !values.rest_is_empty() {
        values.exactly(",")?;
        note_dates.push(read_note_date(values)?);
    }
    Ok(Step::Expect(Expectation::NoteDates(note_dates)))
}

fn read_note_date(values: &mut Values) -> Result<ExpectedNoteDate, String> {
    let words = values.word("a note date's words, in quotes")?.text.clone();
    values.exactly("at")?;
    Ok(ExpectedNoteDate {
        words,
        at: point(values)?,
    })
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
    ("expect drawn note dates", read_note_dates),
    ("expect no drawn note dates", |_| {
        Ok(Step::Expect(Expectation::NoteDates(Vec::new())))
    }),
    ("expect drawing again gives the same frame", |_| {
        Ok(Step::Expect(Expectation::SameFrameDrawnAgain))
    }),
    ("expect device pixels", read_device_pixels),
    (
        "expect paper in place of blocks",
        read_paper_in_place_of_blocks,
    ),
];
