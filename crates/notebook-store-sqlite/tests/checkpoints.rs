use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use notebook_store::{Save, StorageAnswer, StorageRequest};

use crate::support::{Asker, new_library, note_blocks, notebook_save};

const MIB: u64 = 1024 * 1024;

fn log_path(library: &Path) -> PathBuf {
    let mut name = library.as_os_str().to_owned();
    name.push("-wal");
    PathBuf::from(name)
}

fn log_bytes(library: &Path) -> u64 {
    std::fs::metadata(log_path(library)).map_or(0, |metadata| metadata.len())
}

/// A save that writes about 25 KiB of text into each of the first `blocks` blocks of note 0, each round with other
/// words.
fn large_save(round: u32, blocks: usize) -> Save {
    let text = format!("round{round} words ").repeat(1300);
    let texts: Vec<&str> = (0..blocks).map(|_| text.as_str()).collect();
    Save {
        blocks: note_blocks(0, &texts, 0),
        ..Save::default()
    }
}

/// Waits until the storage thread, left with nothing to do, has moved the log into the file.
fn wait_for_an_empty_log(library: &Path) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while log_bytes(library) > 0 {
        assert!(
            Instant::now() < deadline,
            "the log still holds {} bytes",
            log_bytes(library)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_storage_thread_checkpoints_the_log_once_it_has_nothing_to_do() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(1, 1)))),
        Ok(StorageAnswer::Saved)
    );
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(large_save(1, 400)))),
        Ok(StorageAnswer::Saved)
    );
    wait_for_an_empty_log(&library);
    asker.close();
}

#[test]
fn the_log_stays_within_its_limit_while_the_storage_thread_has_work_waiting() {
    let library = new_library();
    let mut asker = Asker::open(&library);
    assert_eq!(
        asker.ask(StorageRequest::Save(Box::new(notebook_save(1, 40)))),
        Ok(StorageAnswer::Saved)
    );
    let (release, held) = mpsc::channel::<()>();
    let holding = asker.send_part_work(move |_transaction| {
        held.recv().expect("the test lets the thread go");
        Ok(())
    });
    let mut save_numbers = Vec::new();
    let mut log_sizes = Vec::new();
    for round in 1..=40 {
        save_numbers.push(asker.send(StorageRequest::Save(Box::new(large_save(round, 40)))));
        let library_path = library.to_path_buf();
        log_sizes.push(asker.send_part_work(move |_transaction| Ok(log_bytes(&library_path))));
    }
    release.send(()).expect("the thread is held");
    holding
        .recv()
        .expect("the holding work ends")
        .expect("it succeeds");
    for number in save_numbers {
        assert_eq!(asker.answer_to(number), Ok(StorageAnswer::Saved));
    }
    let sizes: Vec<u64> = log_sizes
        .into_iter()
        .map(|probe| probe.recv().expect("probed").expect("the probe succeeds"))
        .collect();
    let largest = sizes.iter().copied().max().expect("probed forty times");
    assert!(
        largest > 8 * MIB && largest <= 18 * MIB,
        "the log reached {largest} bytes; it is checkpointed when it passes 16 MiB, and a save adds about one"
    );
    wait_for_an_empty_log(&library);
    asker.close();
}
