use std::collections::HashSet;
use std::fmt;
use std::sync::mpsc;

use notebook_model::{Block, IgnoredWords, NoteId, SyncedSettings, notebook_name_key};
use notebook_store::{
    Content, ContentId, NoteToPut, PartTransaction, PartWork, PartWorkSender, StoreError,
    SyncedNotebook,
};

/// Every notebook, note and block a library file holds, every synced value of a setting and every ignored word, as stored: what devices
/// that agree hold alike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryRows {
    /// The synced values the library holds.
    pub settings: SyncedSettings,
    /// The words ignored.
    pub ignored_words: IgnoredWords,
    /// Every notebook, by id, each with the synced values it holds.
    pub notebooks: Vec<SyncedNotebook>,
    /// Every note, in Recently Deleted or not, by notebook and then by id, each with its blocks in order.
    pub notes: Vec<(NoteToPut, Vec<Block>)>,
}

impl LibraryRows {
    /// Reads every row through `part_work`, in one transaction on the storage thread.
    ///
    /// # Errors
    ///
    /// Says why when storage has ended or a row cannot be read.
    pub fn read(part_work: &PartWorkSender) -> Result<Self, String> {
        let (answer, answered) = mpsc::channel();
        part_work
            .send(Box::new(ReadEveryRow { rows: None, answer }))
            .map_err(|ended| ended.to_string())?;
        answered
            .recv()
            .map_err(|_ended| "the storage thread ended".to_owned())?
            .map_err(|error| format!("the library's rows cannot be read: {error}"))
    }

    /// The first live note that holds no block, if one does.
    #[must_use]
    pub fn live_note_without_a_block(&self) -> Option<NoteId> {
        self.notes
            .iter()
            .find(|(note, blocks)| note.deleted.is_none() && blocks.is_empty())
            .map(|(note, _)| note.id)
    }

    /// Why the order keys of a note's blocks, or the notebooks' names without regard to case, are not unique, if
    /// they are not.
    #[must_use]
    pub fn repeated_order_key_or_name(&self) -> Option<String> {
        let mut names = HashSet::new();
        for SyncedNotebook { notebook, .. } in &self.notebooks {
            if !names.insert(notebook_name_key(&notebook.name)) {
                return Some(format!("two notebooks are named \"{}\"", notebook.name));
            }
        }
        for (note, blocks) in &self.notes {
            let mut keys = HashSet::new();
            if let Some(block) = blocks.iter().find(|block| !keys.insert(block.order_key())) {
                return Some(format!(
                    "two blocks of note {} hold the order key of block {}",
                    note.id,
                    block.id()
                ));
            }
        }
        None
    }

    /// The text of every block of a live note, a block to a line.
    #[must_use]
    pub fn live_text(&self) -> String {
        self.text_where(|note| note.deleted.is_none())
    }

    /// The text of every block, in Recently Deleted or not, a block to a line.
    #[must_use]
    pub fn every_text(&self) -> String {
        self.text_where(|_| true)
    }

    fn text_where(&self, holds: impl Fn(&NoteToPut) -> bool) -> String {
        self.notes
            .iter()
            .filter(|(note, _)| holds(note))
            .flat_map(|(_, blocks)| blocks.iter().map(Block::text))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Whether a block of a live note holds `text`.
    #[must_use]
    pub fn live_note_holds(&self, text: &str) -> bool {
        self.notes
            .iter()
            .filter(|(note, _)| note.deleted.is_none())
            .any(|(_, blocks)| blocks.iter().any(|block| block.text().contains(text)))
    }

    /// The first difference from `other`, in words, or `None` when both hold the same rows.
    #[must_use]
    pub fn difference_from(&self, other: &Self) -> Option<String> {
        if self == other {
            return None;
        }
        if self.settings != other.settings {
            return Some(format!(
                "the library's settings {} against {}",
                settings_words(&self.settings),
                settings_words(&other.settings)
            ));
        }
        if self.ignored_words != other.ignored_words {
            return Some(format!(
                "the ignored words {:?} against {:?}",
                self.ignored_words.iter().collect::<Vec<_>>(),
                other.ignored_words.iter().collect::<Vec<_>>()
            ));
        }
        if self.notebooks != other.notebooks {
            return Some(format!(
                "the notebooks {} against {}",
                notebook_words(&self.notebooks),
                notebook_words(&other.notebooks)
            ));
        }
        for ((note, blocks), (other_note, other_blocks)) in self.notes.iter().zip(&other.notes) {
            if note.id != other_note.id {
                return Some(format!("the note {} against {}", note.id, other_note.id));
            }
            if blocks != other_blocks {
                return Some(format!(
                    "note {} holding {} against {}",
                    note.id,
                    BlockWords(blocks),
                    BlockWords(other_blocks)
                ));
            }
            if note != other_note {
                return Some(format!(
                    "note {} {} against {}",
                    note.id,
                    note_words(note),
                    note_words(other_note)
                ));
            }
        }
        Some(format!(
            "{} notes against {}",
            self.notes.len(),
            other.notes.len()
        ))
    }
}

fn note_words(note: &NoteToPut) -> String {
    format!(
        "in notebook {}, created {}, modified {}, written {:?}, deleted {:?}",
        note.notebook.id(),
        note.created.unix_millis(),
        note.modified.unix_millis(),
        note.written,
        note.deleted.map(notebook_model::Time::unix_millis)
    )
}

fn settings_words(settings: &SyncedSettings) -> String {
    let words: Vec<String> = settings
        .entries()
        .iter()
        .map(|entry| {
            format!(
                "{} on {:?} {:?} at {}",
                entry.setting,
                entry.platform,
                entry.value,
                entry.changed.unix_millis()
            )
        })
        .collect();
    format!("[{}]", words.join(", "))
}

fn notebook_words(notebooks: &[SyncedNotebook]) -> String {
    notebooks
        .iter()
        .map(|synced| {
            let settings = settings_words(&synced.settings);
            format!("\"{}\" with settings {settings}", synced.notebook.name)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

struct BlockWords<'a>(&'a [Block]);

impl fmt::Display for BlockWords<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words: Vec<String> = self
            .0
            .iter()
            .map(|block| format!("{} {:?}", block.id(), block.text()))
            .collect();
        write!(f, "[{}]", words.join(", "))
    }
}

struct ReadEveryRow {
    rows: Option<LibraryRows>,
    answer: mpsc::Sender<Result<LibraryRows, StoreError>>,
}

impl PartWork for ReadEveryRow {
    fn run(&mut self, transaction: &mut PartTransaction<'_>) -> Result<(), StoreError> {
        let notebooks = transaction.read_notebooks()?;
        let mut notes = Vec::new();
        let settings = match transaction
            .read_content(ContentId::LibrarySettings)?
            .content
        {
            Some(Content::LibrarySettings(settings)) => settings,
            _ => SyncedSettings::default(),
        };
        let ignored_words = match transaction.read_content(ContentId::IgnoredWords)?.content {
            Some(Content::IgnoredWords(words)) => words,
            _ => IgnoredWords::default(),
        };
        for SyncedNotebook { notebook, .. } in &notebooks {
            for note in transaction.read_notebook_notes(notebook.id)? {
                let stored = transaction.read_content(ContentId::Note(note))?;
                let Some(Content::Note(note)) = stored.content else {
                    return Err(StoreError::BadRow(format!(
                        "the note {note} cannot be read"
                    )));
                };
                notes.push((note, transaction.read_note_blocks(note.id)?));
            }
        }
        self.rows = Some(LibraryRows {
            settings,
            ignored_words,
            notebooks,
            notes,
        });
        Ok(())
    }

    fn finish(self: Box<Self>, outcome: Result<(), StoreError>) {
        let Self { rows, answer } = *self;
        let read = outcome
            .and_then(|()| rows.ok_or_else(|| StoreError::BadRow("no rows were read".to_owned())));
        let _taken_or_ended = answer.send(read);
    }
}
