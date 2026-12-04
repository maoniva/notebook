use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers};
use host_test::TestHost;
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{FRAME_INTERVAL, open_app, settle};

const ROUNDS: u32 = 20;
const MOST_FRAMES_OF_A_SLIDE: u32 = 200;
const RANDOM_SEED: u64 = 121;
const NOTES_SIDEBAR_KEY: &str = "1";
const INFO_SIDEBAR_KEY: &str = "2";

/// Times opening and closing the sidebars over the library file at `library_file`, in a 1200 by 900 window of the
/// test host, as `measure-sidebars` does.
///
/// The app opens with the notes sidebar open. Each of 20 rounds opens the info sidebar, closes it, closes the notes
/// sidebar and opens it again with their keys, Ctrl+2 and Ctrl+1, and writes `sidebar frame: ms=..` for each frame
/// while a sidebar slides: the key and the first frame after it, then each frame until the app wants none, the app's
/// part with every read it waits for.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails or a sidebar never comes to rest.
pub fn time_sidebars(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    for _ in 0..ROUNDS {
        for key in [
            INFO_SIDEBAR_KEY,
            INFO_SIDEBAR_KEY,
            NOTES_SIDEBAR_KEY,
            NOTES_SIDEBAR_KEY,
        ] {
            slide(&mut host, key, out)?;
            settle(&mut host);
        }
    }
    Ok(())
}

fn slide(host: &mut TestHost<NotebookApp>, key: &str, out: &mut dyn Write) -> Result<(), String> {
    let pressed = KeyEvent {
        key: Key::Character(key.to_owned()),
        state: KeyState::Pressed,
        repeat: false,
        modifiers: Modifiers::NONE.with(ModifierKey::Control),
        text: Some(key.to_owned()),
    };
    let mut started = Instant::now();
    host.send_key(pressed.clone());
    host.send_key(KeyEvent {
        state: KeyState::Released,
        ..pressed
    });
    for _ in 0..MOST_FRAMES_OF_A_SLIDE {
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        let drawn = host.refresh().is_some();
        if !drawn {
            return Ok(());
        }
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        writeln!(out, "sidebar frame: ms={milliseconds:.3}").map_err(|error| error.to_string())?;
        started = Instant::now();
    }
    Err(format!("the sidebar of Ctrl+{key} never came to rest"))
}
