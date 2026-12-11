use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use host_test::TestHost;
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{INFO_SIDEBAR_KEY, control_rect, open_app, press_with_control, settle};

const TIMED_FRAMES: u32 = 1000;
const FRAMES_UNTIL_THE_PROCESSOR_IS_AT_SPEED: u32 = 1000;
const TURNS_UNTIL_AT_REST: u32 = 200;
const WAIT_OF_A_TURN: Duration = Duration::from_millis(1);
const RANDOM_SEED: u64 = 343;

/// Times frames in which nothing changed, over the library file at `library_file`, in a 1200 by 900 window of the
/// test host with both sidebars open, as `measure-unchanged-frames` does.
///
/// # Errors
///
/// Returns why when the app does not come to rest, as [`app_at_rest_with_both_sidebars`] does, or when a frame draws anything
/// again, as [`time_unchanged_frames_on`] does.
pub fn time_unchanged_frames(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    time_unchanged_frames_on(&mut app_at_rest_with_both_sidebars(library_file)?, out)
}

/// The app at rest over the library file at `library_file`, in a 1200 by 900 window of the test host with both
/// sidebars open: the app opens with the notes sidebar open, and Ctrl+2 opens the info sidebar.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails or when a sidebar does not
/// show.
pub fn app_at_rest_with_both_sidebars(
    library_file: PathBuf,
) -> Result<TestHost<NotebookApp>, String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    press_with_control(&mut host, INFO_SIDEBAR_KEY);
    come_to_rest(&mut host);
    for sidebar in ["Notes Sidebar", "Info Sidebar"] {
        control_rect(&host, sidebar, |description| description.label == sidebar)?;
    }
    Ok(host)
}

/// Draws frames that the app of `host`, at rest, did not ask for, writing `unchanged frame: ms=..` for 1,000 of them.
///
/// The time is the app's part. The 1,000 frames before them are not timed, since in those a processor that slowed
/// while the app rested comes up to speed. No time of the host's passes between them, so the caret does not blink.
///
/// # Errors
///
/// Returns why when a frame, timed or not, draws anything again, since something then changed.
pub fn time_unchanged_frames_on(
    host: &mut TestHost<NotebookApp>,
    out: &mut dyn Write,
) -> Result<(), String> {
    for _ in 0..FRAMES_UNTIL_THE_PROCESSOR_IS_AT_SPEED {
        time_unchanged_frame(host)?;
    }
    for _ in 0..TIMED_FRAMES {
        let milliseconds = time_unchanged_frame(host)?;
        writeln!(out, "unchanged frame: ms={milliseconds:.3}")
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn time_unchanged_frame(host: &mut TestHost<NotebookApp>) -> Result<f64, String> {
    let started = Instant::now();
    host.force_frame();
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    let views = host.app().drawn_again();
    let blocks = host.app().blocks_drawn_again().len();
    if !views.is_empty() || blocks > 0 {
        return Err(format!(
            "a frame drew again {blocks} blocks and the views {views:?}, though nothing should have changed"
        ));
    }
    Ok(milliseconds)
}

fn come_to_rest(host: &mut TestHost<NotebookApp>) {
    for _ in 0..TURNS_UNTIL_AT_REST {
        std::thread::sleep(WAIT_OF_A_TURN);
        settle(host);
    }
}
