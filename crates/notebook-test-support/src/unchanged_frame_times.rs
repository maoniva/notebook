use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use host_contract::{Key, KeyEvent, KeyState, ModifierKey, Modifiers};
use host_test::TestHost;
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{control_rect, open_app, settle};

const FRAMES: u32 = 1000;
const FRAMES_UNTIL_THE_PROCESSOR_IS_AT_SPEED: u32 = 1000;
const TURNS_TO_REST: u32 = 200;
const TURN_TO_REST: Duration = Duration::from_millis(1);
const RANDOM_SEED: u64 = 343;
const INFO_SIDEBAR_KEY: &str = "2";

/// Times frames in which nothing changed, over the library file at `library_file`, in a 1200 by 900 window of the
/// test host with both sidebars open, as `measure-unchanged-frames` does.
///
/// The app opens with the notes sidebar open; Ctrl+2 opens the info sidebar, and the app comes to rest. Then frames are drawn
/// that the app did not ask for: 1,000 not timed, in which a processor that slowed while the app rested comes up to
/// speed, and 1,000 for each of which `unchanged frame: ms=..` is written, the app's part. No time passes between
/// them, so the caret does not blink.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, when a sidebar does not
/// show or when a frame draws anything again, since something then changed.
pub fn time_unchanged_frames(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    open_info_sidebar(&mut host);
    come_to_rest(&mut host);
    for sidebar in ["Notes Sidebar", "Info Sidebar"] {
        control_rect(&host, sidebar, |description| description.label == sidebar)?;
    }
    for _ in 0..FRAMES_UNTIL_THE_PROCESSOR_IS_AT_SPEED {
        host.force_frame();
    }
    for number in 1..=FRAMES {
        let started = Instant::now();
        host.force_frame();
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        let views = host.app().drawn_again();
        let blocks = host.app().blocks_drawn_again().len();
        if !views.is_empty() || blocks > 0 {
            return Err(format!(
                "frame {number} drew again {blocks} blocks and the views {views:?}, though nothing should have \
                 changed"
            ));
        }
        writeln!(out, "unchanged frame: ms={milliseconds:.3}")
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn open_info_sidebar(host: &mut TestHost<NotebookApp>) {
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Character(INFO_SIDEBAR_KEY.to_owned()),
            text: Some(INFO_SIDEBAR_KEY.to_owned()),
            state,
            repeat: false,
            modifiers: Modifiers::NONE.with(ModifierKey::Control),
        });
    }
}

fn come_to_rest(host: &mut TestHost<NotebookApp>) {
    for _ in 0..TURNS_TO_REST {
        std::thread::sleep(TURN_TO_REST);
        settle(host);
    }
}
