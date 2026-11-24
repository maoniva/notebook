//! PROTOTYPE. A storage thread of the app's own that reads a generated library and answers worker values.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::reactive::WorkRequest;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSummary {
    pub note_row: i64,
    pub preview: String,
    pub day: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub note: usize,
    pub snippet: String,
}

/// A value shared with the storage thread, equal only to itself, so comparing one costs nothing.
#[derive(Debug)]
pub struct Shared<T>(pub Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub type Notes = Shared<Vec<NoteSummary>>;
pub type Hits = Shared<Vec<SearchHit>>;

/// What the note list shows: the notebook's notes, or the search hits among them.
#[derive(Clone, Debug, PartialEq)]
pub enum ShownRows {
    Notes(Notes),
    Hits { notes: Notes, hits: Hits },
    Nothing,
}

enum Job {
    Notes(WorkRequest<Notes>),
    Search(String, Notes, WorkRequest<ShownRows>),
}

#[derive(Clone)]
pub struct Library {
    jobs: Sender<Job>,
}

impl Library {
    pub fn open(path: PathBuf, repeat: usize, search_delay: Duration) -> Self {
        let (jobs, received) = channel::<Job>();
        std::thread::Builder::new()
            .name("storage".into())
            .spawn(move || {
                let connection = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).expect("library file");
                for job in received {
                    match job {
                        Job::Notes(request) => request.answer(Shared(Arc::new(read_notes(&connection, repeat)))),
                        Job::Search(text, notes, request) => {
                            if request.overtaken() {
                                continue;
                            }
                            std::thread::sleep(search_delay);
                            let hits = Shared(Arc::new(search(&connection, &text, &notes.0)));
                            request.answer(ShownRows::Hits { notes, hits });
                        }
                    }
                }
            })
            .expect("storage thread");
        Self { jobs }
    }

    pub fn read_notes(&self, request: WorkRequest<Notes>) {
        let _ = self.jobs.send(Job::Notes(request));
    }

    pub fn search(&self, text: String, notes: Notes, request: WorkRequest<ShownRows>) {
        let _ = self.jobs.send(Job::Search(text, notes, request));
    }
}

fn read_notes(connection: &Connection, repeat: usize) -> Vec<NoteSummary> {
    let mut statement = connection
        .prepare(
            "SELECT note_row, coalesce(preview, ''), coalesce(written, created / 86400000) FROM notes \
             WHERE deleted IS NULL ORDER BY coalesce(written, created / 86400000) DESC, created DESC",
        )
        .expect("notes query");
    let notes: Vec<NoteSummary> = statement
        .query_map([], |row| Ok(NoteSummary { note_row: row.get(0)?, preview: row.get(1)?, day: row.get(2)? }))
        .expect("notes")
        .map(|note| note.expect("note"))
        .collect();
    let mut repeated = Vec::with_capacity(notes.len() * repeat);
    for copy in 0..repeat {
        for note in &notes {
            let mut note = note.clone();
            note.note_row += i64::try_from(copy).unwrap_or(0) * 1_000_000;
            repeated.push(note);
        }
    }
    repeated
}

fn search(connection: &Connection, text: &str, notes: &[NoteSummary]) -> Vec<SearchHit> {
    let terms: Vec<String> =
        text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}\"*")).collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut statement = connection
        .prepare_cached(
            "SELECT b.note_row, min(b.order_key), b.text FROM block_search JOIN blocks AS b ON b.block_row = block_search.rowid \
             JOIN notes AS n ON n.note_row = b.note_row WHERE block_search MATCH ?1 AND n.deleted IS NULL \
             GROUP BY b.note_row",
        )
        .expect("search query");
    let found: std::collections::HashMap<i64, String> = statement
        .query_map([terms.join(" ")], |row| Ok((row.get(0)?, row.get(2)?)))
        .expect("search")
        .map(|hit| hit.expect("hit"))
        .collect();
    let mut hits: Vec<SearchHit> = notes
        .iter()
        .enumerate()
        .filter_map(|(index, note)| {
            let snippet = found.get(&note.note_row)?;
            Some(SearchHit { note: index, snippet: snippet.chars().take(80).collect() })
        })
        .collect();
    hits.truncate(100);
    hits
}
