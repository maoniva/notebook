use host_contract::HostRequest;
use notebook_model::Time;
use notebook_store::NoteSummary;

use super::ScriptRun;
use crate::script::launch_time::utc_words;
use crate::script::recorded_storage::{BLOCK_READS, SAVE_ANSWERS, SaveAnswer, SentBlockRead};
use crate::script::saving_steps::{StorageReplies, StorageStep};
use crate::script::steps::{SavedAnchor, SavingExpectation};

type NoteTime = (&'static str, fn(&NoteSummary) -> Time);

const CREATED: NoteTime = ("created", |summary| summary.created);

const MODIFIED: NoteTime = ("modified", |summary| summary.modified);

impl ScriptRun {
    pub(super) fn take_storage_step(&mut self, step: &StorageStep) -> Result<(), String> {
        match *step {
            StorageStep::RefuseSaves(refusing) => self.storage.refuse_saves(refusing),
            StorageStep::RefuseBlockReads => self.storage.refuse_block_reads(),
            StorageStep::TakesTime(time) => self.storage.take_time_over_saves(time),
            StorageStep::Replies(replies) => {
                if replies != StorageReplies::LetThrough {
                    self.storage
                        .hold_replies_back(replies == StorageReplies::HeldBack);
                }
                if replies != StorageReplies::HeldBack {
                    self.storage.let_replies_through();
                    self.host.pass_thread_wakes();
                }
            }
            StorageStep::LetThroughToSearch(ref text) => {
                self.storage.let_replies_through_to_search(text)?;
                self.host.pass_thread_wakes();
            }
        }
        Ok(())
    }

    pub(super) fn check_saving(&self, step: &SavingExpectation) -> Result<(), String> {
        match *step {
            SavingExpectation::SaveAnswers(ref expected) => self.check_save_answers(expected),
            SavingExpectation::BlockReads(ref expected) => self.check_block_reads(expected),
            SavingExpectation::WindowCloses(expected) => self.check_window_closes(expected),
            SavingExpectation::NoteModified { note, time } => {
                self.check_note_time(note, time, MODIFIED)
            }
            SavingExpectation::NoteCreated { note, time } => {
                self.check_note_time(note, time, CREATED)
            }
            SavingExpectation::NotebookName(ref expected) => self.check_notebook_name(expected),
            SavingExpectation::LibraryNotebooks(ref expected) => {
                self.check_library_notebooks(expected)
            }
            SavingExpectation::ViewportAnchor(expected) => self.check_viewport_anchor(expected),
        }
    }

    fn check_save_answers(&self, expected: &[SaveAnswer]) -> Result<(), String> {
        let answered = self.storage.take_save_answers();
        if answered == expected {
            return Ok(());
        }
        Err(format!(
            "expected the saves answered {}, but they were answered {}",
            words_for(expected, SAVE_ANSWERS),
            words_for(&answered, SAVE_ANSWERS)
        ))
    }

    fn check_block_reads(&self, expected: &[SentBlockRead]) -> Result<(), String> {
        let sent = self.storage.take_block_reads();
        let matches = |(expected, sent): (&SentBlockRead, &SentBlockRead)| {
            expected.read == sent.read
                && expected.count.is_none_or(|count| sent.count == Some(count))
        };
        if sent.len() == expected.len() && expected.iter().zip(&sent).all(matches) {
            return Ok(());
        }
        Err(format!(
            "expected the block reads {}, but the app sent {}",
            counted_words_for(expected),
            counted_words_for(&sent)
        ))
    }

    fn check_window_closes(&self, expected: bool) -> Result<(), String> {
        let asked = self.requests.contains(&HostRequest::Close);
        match (expected, asked) {
            (true, false) => {
                Err("expected the window to close, but the app has not asked to close".to_owned())
            }
            (false, true) => {
                Err("expected the window to stay open, but the app asked to close".to_owned())
            }
            _ => Ok(()),
        }
    }

    fn check_note_time(
        &self,
        note: usize,
        expected: Time,
        (which, time_of): NoteTime,
    ) -> Result<(), String> {
        let id = self.names.note(note)?;
        let expected_text = utc_words(expected);
        let time = self
            .host
            .app()
            .notes()
            .iter()
            .find(|summary| summary.id == id)
            .map(time_of)
            .ok_or_else(|| {
                format!(
                    "expected note {note} {which} at {expected_text}, but the notebook is not open"
                )
            })?;
        if time == expected {
            return Ok(());
        }
        Err(format!(
            "expected note {note} {which} at {expected_text}, but it was {which} at {}",
            utc_words(time)
        ))
    }

    fn check_notebook_name(&self, expected: &str) -> Result<(), String> {
        match self.host.app().notebook_name() {
            Some(name) if name == expected => Ok(()),
            Some(name) => Err(format!(
                "expected the notebook named \"{expected}\", but it is named \"{name}\""
            )),
            None => Err(format!(
                "expected the notebook named \"{expected}\", but no notebook is open"
            )),
        }
    }

    fn check_viewport_anchor(&self, expected: SavedAnchor) -> Result<(), String> {
        let expected_text = format!(
            "the viewport anchor at {}, {} pixels below the viewport top",
            expected.block, expected.distance_below_viewport_top
        );
        let Some(anchor) = self.host.app().viewport_anchor() else {
            return Err(format!("expected {expected_text}, but there is none"));
        };
        let block = self.names.name_of(anchor.block);
        if block == Some(expected.block)
            && anchor.distance_below_viewport_top == i64::from(expected.distance_below_viewport_top)
        {
            return Ok(());
        }
        let name = block.map_or_else(
            || "a block the library does not name".to_owned(),
            |name| name.to_string(),
        );
        Err(format!(
            "expected {expected_text}, but it is at {name}, {} pixels below the viewport top",
            anchor.distance_below_viewport_top
        ))
    }
}

fn words_for<T: PartialEq>(items: &[T], words: &[(&str, T)]) -> String {
    if items.is_empty() {
        return "none".to_owned();
    }
    items
        .iter()
        .map(|item| {
            words
                .iter()
                .find(|(_, named)| named == item)
                .map_or("an unnamed one", |(said, _)| said)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn counted_words_for(reads: &[SentBlockRead]) -> String {
    if reads.is_empty() {
        return "none".to_owned();
    }
    let reads: Vec<String> = reads
        .iter()
        .map(|sent| {
            let words = words_for(&[sent.read], BLOCK_READS);
            sent.count.map_or_else(
                || words.clone(),
                |count| format!("{words} of {count} blocks"),
            )
        })
        .collect();
    reads
        .chunk_by(|ahead, behind| ahead == behind)
        .map(|same| {
            if same.len() == 1 {
                same[0].clone()
            } else {
                format!("{} {}", same.len(), same[0])
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
