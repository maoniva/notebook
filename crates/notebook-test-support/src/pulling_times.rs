use std::io::Write;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use geometry::Size;
use host_test::{TestHost, TestKeyStore, linux_desktop_state};
use notebook_app::{KeyStoreServices, NotebookApp, wall_clock};
use notebook_store::PartWorkSender;
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::SYNC_FILE_PART;
use sync_protocol::Timestamp;
use sync_test_server::MemoryServer;

use crate::generated_library::refuse_protected_data_folder;
use crate::recipe::Recipe;
use crate::sync_harness::{
    AppSide, DeviceEngine, HARNESS_START, MessagesForTheApp, PartWorkTimes, RoundEnd,
    sync_library_file,
};
use crate::{LibraryRows, make_generated_library};

const WINDOW: Size = Size::new(1200.0, 900.0);
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MILLISECONDS_BETWEEN_KEYS: u64 = 50;
const KEYS_BETWEEN_SAVES: u32 = 4;
const SAVE_DELAY_PASSED: Duration = Duration::from_millis(900);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const TYPED_WORDS: &str = "the quick brown fox jumps over the lazy dog ";
const RANDOM_SEED: u64 = 164;
const SERVER_SEED: u64 = 164;
const OTHER_DEVICE_SEED: u8 = 1;
const MEASURED_DEVICE_SEED: u8 = 2;
const OTHER_DEVICE_RECIPE_SEED: u64 = 470;

/// Times typing and saving while the sync engine pulls and applies another device's large library, as
/// `measure-saving-while-pulling` does.
///
/// The other device's library is the large generated library made with another seed, so that none of its 20,152
/// records is one of the measured file's, made at `other_library_file` and pushed to the in-memory server first. The
/// measured app then opens `library_file` in a 1200 by 900 window of the test host, with its saved viewport anchor
/// and the caret there, and joins that library through the test key store, its engine on a thread of its own. Until
/// the engine's round ends, it types a letter every 50 ms, writing `key: ms=..` for each, the letter and the frame
/// after it; after every 4 letters it lets the save come due, writing `save: ms=..` for the save, from the host's
/// tick that makes it to its answer; and whenever the engine has sent the app messages, it takes them in, writing
/// `taking in: ms=.. messages=..`, the wake and the frame after it, which write each remote change on the storage
/// thread and lay it out. It ends with `part work <kind>: ms=.. records=..` for each piece of part work the engine
/// ran, and `pulled: notebooks=.. blocks=..`, what the measured file holds after.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, a round fails, or the measured file does not hold the other device's notebook
/// at the end.
pub fn time_saving_while_pulling(
    library_file: &Path,
    other_library_file: &Path,
    out: &mut dyn Write,
) -> Result<(), String> {
    refuse_protected_data_folder(library_file)?;
    refuse_protected_data_folder(other_library_file)?;
    let (key_store, mut server) = push_the_other_library(other_library_file)?;
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])
        .map_err(|error| format!("the storage thread cannot start: {error}"))?;
    let rows_reader = part_work.clone();
    let (mut engine, engine_end) = DeviceEngine::new(part_work, MEASURED_DEVICE_SEED);
    let messages = engine.messages_for_the_app();
    let part_work_times = engine.time_part_work();
    let app = NotebookApp::new(
        storage,
        library_file.to_path_buf(),
        wall_clock(),
        RANDOM_SEED,
    )
    .with_sync_engine(engine_end)
    .with_key_store_services(KeyStoreServices::of_tests());
    let mut host = TestHost::new(app, linux_desktop_state(WINDOW));
    host.use_key_store(key_store.another_device());
    settle(&mut host);

    let (round_ended, round_end) = mpsc::channel();
    let engine_thread = thread::Builder::new()
        .name("measured engine".to_owned())
        .spawn(move || {
            let ended =
                engine.run_round(&mut server, &mut AppSide::OnAnotherThread, RoundEnd::AtRest);
            let _told = round_ended.send(ended.map(|_done| ()));
        })
        .map_err(|error| format!("the engine's thread cannot start: {error}"))?;
    let ended = type_until_the_round_ends(&mut host, &messages, &round_end, out)?;
    engine_thread
        .join()
        .map_err(|_panicked| "the engine's thread panicked".to_owned())?;
    ended?;
    take_in_messages(&mut host, &messages, out)?;
    settle(&mut host);
    write_part_work_and_rows(&part_work_times, &rows_reader, out)
}

fn push_the_other_library(
    other_library_file: &Path,
) -> Result<(TestKeyStore, MemoryServer), String> {
    let mut key_store = TestKeyStore::default();
    let mut server = MemoryServer::new(
        Timestamp::new(HARNESS_START).ok_or("the harness's time is not a timestamp")?,
        SERVER_SEED,
    );
    let other_recipe = Recipe {
        seed: OTHER_DEVICE_RECIPE_SEED,
        ..Recipe::LARGE
    };
    make_generated_library(&other_recipe, other_library_file).map_err(|error| error.to_string())?;
    sync_library_file(
        other_library_file,
        &mut key_store,
        &mut server,
        OTHER_DEVICE_SEED,
    )?;
    Ok((key_store, server))
}

fn type_until_the_round_ends(
    host: &mut TestHost<NotebookApp>,
    messages: &MessagesForTheApp,
    round_end: &mpsc::Receiver<Result<(), String>>,
    out: &mut dyn Write,
) -> Result<Result<(), String>, String> {
    let mut typed = TYPED_WORDS.chars().cycle();
    let mut keys_since_save = 0;
    loop {
        if let Ok(ended) = round_end.try_recv() {
            return Ok(ended);
        }
        let key_due = Instant::now() + Duration::from_millis(MILLISECONDS_BETWEEN_KEYS);
        while Instant::now() < key_due {
            take_in_messages(host, messages, out)?;
            thread::sleep(Duration::from_millis(1));
        }
        let letter = typed.next().unwrap_or(' ');
        let started = Instant::now();
        host.commit_text(&letter.to_string());
        host.advance_time(Duration::from_millis(MILLISECONDS_BETWEEN_KEYS));
        host.refresh();
        write_time(out, "key", started, "")?;
        keys_since_save += 1;
        if keys_since_save == KEYS_BETWEEN_SAVES {
            keys_since_save = 0;
            let started = Instant::now();
            host.advance_time(SAVE_DELAY_PASSED);
            write_time(out, "save", started, "")?;
            host.refresh();
        }
    }
}

fn write_part_work_and_rows(
    part_work_times: &PartWorkTimes,
    rows_reader: &PartWorkSender,
    out: &mut dyn Write,
) -> Result<(), String> {
    for (piece, took) in part_work_times.taken() {
        writeln!(
            out,
            "part work {}: ms={:.3} records={}",
            piece.kind,
            took.as_secs_f64() * 1000.0,
            piece.records
        )
        .map_err(|error| error.to_string())?;
    }
    let rows = LibraryRows::read(rows_reader)?;
    writeln!(
        out,
        "pulled: notebooks={} blocks={}",
        rows.notebooks.len(),
        rows.notes
            .iter()
            .map(|(_, blocks)| blocks.len())
            .sum::<usize>()
    )
    .map_err(|error| error.to_string())?;
    if rows.notebooks.len() < 2 {
        return Err("the measured library does not hold the other device's notebook".to_owned());
    }
    Ok(())
}

fn take_in_messages(
    host: &mut TestHost<NotebookApp>,
    messages: &MessagesForTheApp,
    out: &mut dyn Write,
) -> Result<(), String> {
    host.answer_key_store_requests();
    let waiting = messages.waiting();
    if waiting == 0 {
        return Ok(());
    }
    let started = Instant::now();
    host.pass_thread_wakes();
    host.refresh();
    write_time(out, "taking in", started, &format!(" messages={waiting}"))
}

fn write_time(out: &mut dyn Write, what: &str, started: Instant, rest: &str) -> Result<(), String> {
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    writeln!(out, "{what}: ms={milliseconds:.3}{rest}").map_err(|error| error.to_string())
}

fn settle(host: &mut TestHost<NotebookApp>) {
    for _ in 0..MOST_FRAMES_TO_SETTLE {
        thread::sleep(Duration::from_millis(1));
        host.answer_key_store_requests();
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        if host.refresh().is_none() && host.app().viewport_anchor().is_some() {
            return;
        }
    }
}
