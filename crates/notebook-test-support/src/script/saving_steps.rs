use std::time::Duration;

use host_contract::Lifecycle;

use crate::script::block_lines::quoted;
use crate::script::recorded_storage::{BLOCK_READS, SAVE_ANSWERS, SentBlockRead};
use crate::script::steps::{
    Expectation, InputStep, ReadStep, SavedAnchor, SavingExpectation, Step, block_name,
};
use crate::script::words::Values;

/// The steps about the lifecycle, storage and the person's own state that storage keeps, read beside the others.
pub const SAVING_STEPS: &[(&str, ReadStep)] = &[
    ("expect text size", |values| {
        Ok(Step::Expect(Expectation::TextSize(
            values.number("a whole number of pixels")?,
        )))
    }),
    ("app goes to background", |_| {
        Ok(Step::Input(InputStep::Lifecycle(Lifecycle::Background)))
    }),
    ("app comes to foreground", |_| {
        Ok(Step::Input(InputStep::Lifecycle(Lifecycle::Foreground)))
    }),
    ("device sleeps for", |values| {
        read_wall_clock_step(values, WallClockStep::RunsOnAsleep)
    }),
    ("wall clock is set back", |values| {
        read_wall_clock_step(values, WallClockStep::IsSetBack)
    }),
    ("close window", |_| {
        Ok(Step::Input(InputStep::Lifecycle(Lifecycle::CloseRequested)))
    }),
    ("storage refuses saves", |_| {
        Ok(Step::Input(InputStep::Storage(StorageStep::RefuseSaves(
            true,
        ))))
    }),
    ("storage accepts saves", |_| {
        Ok(Step::Input(InputStep::Storage(StorageStep::RefuseSaves(
            false,
        ))))
    }),
    ("storage refuses reads of blocks", |_| {
        Ok(Step::Input(InputStep::Storage(
            StorageStep::RefuseBlockReads,
        )))
    }),
    ("storage holds replies back", |_| {
        Ok(Step::Input(InputStep::Storage(StorageStep::Replies(
            StorageReplies::HeldBack,
        ))))
    }),
    (
        "storage lets replies through",
        read_storage_lets_replies_through,
    ),
    ("storage answers at once", |_| {
        Ok(Step::Input(InputStep::Storage(StorageStep::Replies(
            StorageReplies::AtOnce,
        ))))
    }),
    ("storage takes", read_storage_takes),
    ("expect saves", read_expect_saves),
    ("expect block reads", read_expect_block_reads),
    ("expect window closes", |_| {
        Ok(Step::Expect(Expectation::Saving(
            SavingExpectation::WindowCloses(true),
        )))
    }),
    ("expect window stays open", |_| {
        Ok(Step::Expect(Expectation::Saving(
            SavingExpectation::WindowCloses(false),
        )))
    }),
    ("expect viewport anchor at", read_expect_viewport_anchor),
    ("expect notebook named", |values| {
        Ok(Step::Expect(Expectation::Saving(
            SavingExpectation::NotebookName(quoted(values)?),
        )))
    }),
    ("expect library notebooks", read_expect_library_notebooks),
];

/// How the wall clock moves apart from the host's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallClockStep {
    /// The device sleeps this long: the wall clock runs on while the host's clock stands still.
    RunsOnAsleep(Duration),
    /// The person or the network sets it back this far.
    IsSetBack(Duration),
}

fn read_wall_clock_step(
    values: &mut Values,
    step: fn(Duration) -> WallClockStep,
) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    values.exactly("ms")?;
    Ok(Step::Input(InputStep::WallClock(step(
        Duration::from_millis(millis),
    ))))
}

fn read_expect_library_notebooks(values: &mut Values) -> Result<Step, String> {
    let mut notebooks = Vec::new();
    loop {
        let name = quoted(values)?;
        values.exactly("with")?;
        let count: u64 = values.number("how many notes")?;
        values.one_of("notes or note", &[("notes", ()), ("note", ())])?;
        notebooks.push((name, count));
        if values.rest_is_empty() {
            break;
        }
        values.exactly(",")?;
    }
    Ok(Step::Expect(Expectation::Saving(
        SavingExpectation::LibraryNotebooks(notebooks),
    )))
}

fn read_storage_lets_replies_through(values: &mut Values) -> Result<Step, String> {
    if !values.next_is("to") {
        return Ok(Step::Input(InputStep::Storage(StorageStep::Replies(
            StorageReplies::LetThrough,
        ))));
    }
    for word in ["to", "the", "search", "for"] {
        values.exactly(word)?;
    }
    Ok(Step::Input(InputStep::Storage(
        StorageStep::LetThroughToSearch(quoted(values)?),
    )))
}

fn read_storage_takes(values: &mut Values) -> Result<Step, String> {
    let millis = values.number("a whole number of milliseconds")?;
    for word in ["ms", "over", "each", "save"] {
        values.exactly(word)?;
    }
    Ok(Step::Input(InputStep::Storage(StorageStep::TakesTime(
        Duration::from_millis(millis),
    ))))
}

fn read_expect_saves(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::Saving(
            SavingExpectation::SaveAnswers(Vec::new()),
        )));
    }
    let mut answers = Vec::new();
    for answer_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut answer_values = Values::new(answer_words);
        answers.push(answer_values.one_of("saved or refused", SAVE_ANSWERS)?);
        answer_values.end()?;
    }
    Ok(Step::Expect(Expectation::Saving(
        SavingExpectation::SaveAnswers(answers),
    )))
}

fn read_expect_block_reads(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::Saving(
            SavingExpectation::BlockReads(Vec::new()),
        )));
    }
    let mut reads = Vec::new();
    for read_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut read_values = Values::new(read_words);
        let count = match read_words.first() {
            Some(word) if !word.quoted && word.text.parse::<usize>().is_ok() => {
                read_values.number("a number of reads")?
            }
            _ => 1,
        };
        let read = read_values.one_of(
            "at launch, forward, backward, of a note or around a place",
            BLOCK_READS,
        )?;
        let block_count = if read_values.next_is("of") {
            read_values.exactly("of")?;
            let block_count = read_values.number("a number of blocks")?;
            read_values.exactly("blocks")?;
            Some(block_count)
        } else {
            None
        };
        reads.extend(std::iter::repeat_n(
            SentBlockRead {
                read,
                count: block_count,
            },
            count,
        ));
        read_values.end()?;
    }
    Ok(Step::Expect(Expectation::Saving(
        SavingExpectation::BlockReads(reads),
    )))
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
    Ok(Step::Expect(Expectation::Saving(
        SavingExpectation::ViewportAnchor(saved_anchor(values)?),
    )))
}

/// A change to how storage answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StorageStep {
    RefuseSaves(bool),
    RefuseBlockReads,
    TakesTime(Duration),
    Replies(StorageReplies),
    /// Lets the replies held back through, in order, up to the reply to the first search for this text held back.
    LetThroughToSearch(String),
}

/// When storage makes its replies ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageReplies {
    HeldBack,
    LetThrough,
    AtOnce,
}
