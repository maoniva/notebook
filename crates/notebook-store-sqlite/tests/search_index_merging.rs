use std::path::Path;
use std::time::{Duration, Instant};

use notebook_store::{Save, StorageAnswer, StorageRequest};
use rusqlite::{Connection, OpenFlags};

use crate::support::{
    Asker, KIB, MIB, ScratchLibrary, log_bytes, new_library, note_blocks, notebook_save,
    notes_found, probed_after_saves_with_the_next_one_waiting, wait_until,
};

const LONGER_THAN_THE_THREAD_WAITS_TO_BE_IDLE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy)]
struct SaveSize {
    blocks: u32,
    words_per_block: u32,
}

const SMALL: SaveSize = SaveSize {
    blocks: 3,
    words_per_block: 200,
};
const LARGE: SaveSize = SaveSize {
    blocks: 330,
    words_per_block: 700,
};

fn save_of_new_words(round: u32, size: SaveSize) -> Save {
    let texts: Vec<String> = (0..size.blocks)
        .map(|block| {
            (0..size.words_per_block)
                .map(|word| format!("round{round:02}block{block}word{word:03}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    Save {
        blocks: note_blocks(0, &texts, 0),
        ..Save::default()
    }
}

fn small_saves(rounds: u32) -> impl Iterator<Item = Save> {
    (0..rounds).map(|round| save_of_new_words(round, SMALL))
}

fn search_index_segments(library: &Path) -> u32 {
    Connection::open_with_flags(library, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .expect("the file opens")
        .query_row(
            "SELECT count(DISTINCT segid) FROM block_search_idx",
            [],
            |row| row.get(0),
        )
        .expect("the segments are counted")
}

fn library_of_one_note() -> (ScratchLibrary, Asker) {
    let library = new_library();
    let mut asker = Asker::open(&library);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(1, 40)))),
        Ok(StorageAnswer::Saved)
    );
    (library, asker)
}

#[test]
fn no_save_waits_for_the_words_of_the_saves_before_it_to_be_merged() {
    let (library, mut asker) = library_of_one_note();
    let log_sizes = probed_after_saves_with_the_next_one_waiting(
        &mut asker,
        &library,
        small_saves(12),
        log_bytes,
    );
    let growths: Vec<u64> = log_sizes.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let most = growths.iter().max().expect("twelve saves");
    let least = growths.iter().min().expect("twelve saves");
    assert!(
        most - least <= 16 * KIB,
        "a save writes about as much as the one before it, whatever number it is, not {growths:?} bytes"
    );
    asker.close();
}

#[test]
fn a_save_of_several_blocks_adds_one_segment_to_the_search_index() {
    let (library, mut asker) = library_of_one_note();
    assert_eq!(
        probed_after_saves_with_the_next_one_waiting(
            &mut asker,
            &library,
            small_saves(3),
            search_index_segments
        ),
        [2, 3, 4]
    );
    asker.close();
}

#[test]
fn the_storage_thread_merges_the_search_index_while_nothing_waits_for_it() {
    let (library, mut asker) = library_of_one_note();
    probed_after_saves_with_the_next_one_waiting(&mut asker, &library, small_saves(12), log_bytes);
    wait_until(
        || search_index_segments(&library) <= 8,
        || {
            format!(
                "the search index still has {} segments",
                search_index_segments(&library)
            )
        },
    );
    assert_eq!(notes_found(&mut asker, "round11block2word199"), 1);
    assert_eq!(notes_found(&mut asker, "round10block2word199"), 0);
    asker.close();
    Connection::open(&library)
        .expect("the file opens")
        .execute_batch(
            "INSERT INTO block_search (block_search, rank) VALUES ('integrity-check', 1)",
        )
        .expect("the search index holds the words of the blocks");
}

#[test]
fn the_log_stays_within_its_limit_while_a_large_search_index_is_merged() {
    let (library, mut asker) = library_of_one_note();
    let mut largest = 0;
    for round in 0..9 {
        let save = save_of_new_words(round, LARGE);
        assert_eq!(
            asker.ask(StorageRequest::Save(Box::new(save))),
            Ok(StorageAnswer::Saved)
        );
        let mut bytes = log_bytes(&library);
        let mut last_changed = Instant::now();
        wait_until(
            || {
                let bytes_before = std::mem::replace(&mut bytes, log_bytes(&library));
                if bytes != bytes_before {
                    last_changed = Instant::now();
                }
                largest = largest.max(bytes);
                bytes <= 4 * MIB && last_changed.elapsed() > LONGER_THAN_THE_THREAD_WAITS_TO_BE_IDLE
            },
            || {
                format!(
                    "the idle thread left {} bytes in the log",
                    log_bytes(&library)
                )
            },
        );
    }
    assert!(
        largest > 14 * MIB && largest <= 18 * MIB,
        "the log reached {largest} bytes; a save alone takes it to 11 MiB, and it is checkpointed when it passes 16"
    );
    asker.close();
}
