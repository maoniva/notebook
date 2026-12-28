use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use geometry::Rect;
use host_test::TestHost;
use interface_kit::Role;
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{FRAME_INTERVAL, click, control_rect, open_app, settle};

const MOST_WAITS_FOR_AN_ANSWER: u32 = 10_000;
const ROUNDS: u32 = 4;
const RANDOM_SEED: u64 = 136;

/// What is typed into the search field, one letter at a time: a rare word, the two most common, two words in
/// different blocks, and a word with accents typed without them.
pub const SEARCHES: [&str; 5] = ["rendezvous", "a", "the", "garden kept", "resume"];

/// Times searching the library file at `library_file` from the notes sidebar's search field, which its search button
/// grows into, in a 1200 by 900 window of the test host, as `measure-search` does.
///
/// It types each of [`SEARCHES`] into the search field a letter at a time, four times over, writing `search letter:
/// ms=..` for each letter: from the letter reaching the field to the frame that shows the answer to its search, with
/// the search on the storage thread, which the app does not wait for, and the frames drawn while it was out. After
/// each search it empties the field with its clear button.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, the search button never shows
/// or a search is never answered.
pub fn time_search(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    let search_button = labelled(&host, Role::Button, "Search")?;
    click(&mut host, search_button);
    settle(&mut host);
    for _ in 0..ROUNDS {
        for search in SEARCHES {
            for letter in search.chars() {
                let started = Instant::now();
                host.commit_text(&letter.to_string());
                wait_for_the_answer(&mut host)?;
                let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
                writeln!(out, "search letter: ms={milliseconds:.3}")
                    .map_err(|error| error.to_string())?;
            }
            let clear = labelled(&host, Role::Button, "Clear")?;
            click(&mut host, clear);
            settle(&mut host);
        }
    }
    Ok(())
}

fn wait_for_the_answer(host: &mut TestHost<NotebookApp>) -> Result<(), String> {
    for _ in 0..MOST_WAITS_FOR_AN_ANSWER {
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        host.refresh();
        if host.app().search_is_answered() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_micros(100));
    }
    Err("a search was never answered".to_owned())
}

fn labelled(host: &TestHost<NotebookApp>, role: Role, label: &str) -> Result<Rect, String> {
    control_rect(host, &format!("{role:?} labelled {label}"), |description| {
        description.role == role && description.label == label
    })
}
