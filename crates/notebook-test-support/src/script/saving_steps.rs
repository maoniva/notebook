use std::time::Duration;

use host_contract::Lifecycle;

use crate::script::block_lines::quoted;
use crate::script::recorded_storage::SAVE_ANSWERS;
use crate::script::steps::{ReadStep, SavedAnchor, Step, block_name};
use crate::script::words::Values;

/// The steps about the lifecycle, storage and the person's own state that storage keeps, read beside the others.
pub const SAVING_STEPS: &[(&str, ReadStep)] = &[
    ("expect text size", |values| {
        Ok(Step::ExpectTextSize(
            values.number("a whole number of pixels")?,
        ))
    }),
    ("app goes to background", |_| {
        Ok(Step::Lifecycle(Lifecycle::Background))
    }),
    ("app comes to foreground", |_| {
        Ok(Step::Lifecycle(Lifecycle::Foreground))
    }),
    ("close window", |_| {
        Ok(Step::Lifecycle(Lifecycle::CloseRequested))
    }),
    ("storage refuses saves", |_| Ok(Step::RefuseSaves(true))),
    ("storage accepts saves", |_| Ok(Step::RefuseSaves(false))),
    ("storage takes", read_storage_takes),
    ("expect saves", read_expect_saves),
    ("expect window closes", |_| {
        Ok(Step::ExpectWindowCloses(true))
    }),
    ("expect window stays open", |_| {
        Ok(Step::ExpectWindowCloses(false))
    }),
    ("expect viewport anchor at", read_expect_viewport_anchor),
    ("expect notebook named", |values| {
        Ok(Step::ExpectNotebookName(quoted(values)?))
    }),
];

fn read_storage_takes(values: &mut Values) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    for word in ["ms", "over", "each", "save"] {
        values.exactly(word)?;
    }
    Ok(Step::StorageTakesTime(Duration::from_millis(millis)))
}

fn read_expect_saves(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::ExpectSaveAnswers(Vec::new()));
    }
    let mut answers = Vec::new();
    for answer_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut answer_values = Values::new(answer_words);
        answers.push(answer_values.one_of("saved or refused", SAVE_ANSWERS)?);
        answer_values.end()?;
    }
    Ok(Step::ExpectSaveAnswers(answers))
}

/// A viewport anchor written as `note <n> block <n>, <d> pixels below the viewport top`.
pub fn saved_anchor(values: &mut Values) -> Result<SavedAnchor, String> {
    let block = block_name(values)?;
    values.exactly(",")?;
    let distance_below_viewport_top = values.number("a distance in pixels")?;
    for word in ["pixels", "below", "the", "viewport", "top"] {
        values.exactly(word)?;
    }
    Ok(SavedAnchor {
        block,
        distance_below_viewport_top,
    })
}

fn read_expect_viewport_anchor(values: &mut Values) -> Result<Step, String> {
    Ok(Step::ExpectViewportAnchor(saved_anchor(values)?))
}
