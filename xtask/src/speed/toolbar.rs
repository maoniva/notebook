use std::path::Path;
use std::thread;
use std::time::Duration;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;
use super::typing::{
    FRAME_BUDGET_ROW, TypedKey, at_rank, keys_between, print_key_times, share_budget,
};

pub const MEASUREMENT: Measurement = Measurement {
    name: "toolbar",
    summary: "formats a word of the 8,200-block note with the toolbar shown over it, and again with it hidden",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "toolbar.log";
const SHOWN_STARTED: &str = "formatting with the toolbar shown started";
const SHOWN_STOPPED: &str = "formatting with the toolbar shown stopped";
const HIDDEN_STARTED: &str = "formatting with the toolbar hidden started";
const HIDDEN_STOPPED: &str = "formatting with the toolbar hidden stopped";
const PRESSES: usize = 40;
const WAIT_AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(2);
const WAIT_AFTER_A_PHASE: Duration = Duration::from_millis(500);

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    measuring::save_viewport_anchor(root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
    let mut screen = measuring::VirtualScreen::start(root, folder)?;
    let quiet = measuring::QuietLease::acquire()?;
    let program = screen.launch(root, &library, &folder.join(LOG_FILE))?;
    program.wait_for_first_frame()?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    screen.point_at_the_window()?;
    screen.send_input("keys click click sleep1")?;
    let presses = vec!["ctrl+b"; PRESSES].join(" ");
    program.write_to_log(&format!(
        "{SHOWN_STARTED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    screen.send_input(&format!("keys {presses}"))?;
    thread::sleep(WAIT_AFTER_A_PHASE);
    program.write_to_log(&format!(
        "{SHOWN_STOPPED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    screen.send_input("keys shift+Right sleep1")?;
    program.write_to_log(&format!(
        "{HIDDEN_STARTED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    screen.send_input(&format!("keys {presses}"))?;
    thread::sleep(WAIT_AFTER_A_PHASE);
    program.write_to_log(&format!(
        "{HIDDEN_STOPPED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    program.stop();
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let shown = keys_between(
        &log,
        log.value(SHOWN_STARTED, "unix_ms")?,
        log.value(SHOWN_STOPPED, "unix_ms")?,
    )?;
    let hidden = keys_between(
        &log,
        log.value(HIDDEN_STARTED, "unix_ms")?,
        log.value(HIDDEN_STOPPED, "unix_ms")?,
    )?;
    let drew_a_frame = |keys: Vec<TypedKey>| -> Vec<TypedKey> {
        keys.into_iter()
            .filter(|key| key.to_its_frame().is_some())
            .collect()
    };
    let (shown, hidden) = (drew_a_frame(shown), drew_a_frame(hidden));
    if shown.is_empty() || hidden.is_empty() {
        return Err(format!(
            "{LOG_FILE} has no key pressed in one of its phases"
        ));
    }
    println!(
        "Bold pressed {PRESSES} times on a word of the 8,200-block note, with the toolbar shown over it: {} keys drew a \
         frame, the Control key's own presses drawing none\n",
        shown.len()
    );
    print_key_times(&shown);
    println!(
        "\nThe same with the toolbar hidden: {} keys drew a frame\n",
        hidden.len()
    );
    print_key_times(&hidden);
    let median = |keys: &[TypedKey], time_of: fn(&TypedKey) -> Option<f64>| {
        Sorted::new(keys.iter().filter_map(time_of).collect()).median()
    };
    println!(
        "\nWhat the toolbar adds to a key's frame, at the median: {:.2} ms to the app's part, {:.2} ms to drawing and \
         presenting, {:.2} ms from the key to its frame\n",
        median(&shown, TypedKey::app_part) - median(&hidden, TypedKey::app_part),
        median(&shown, TypedKey::drawing) - median(&hidden, TypedKey::drawing),
        median(&shown, TypedKey::to_its_frame) - median(&hidden, TypedKey::to_its_frame),
    );
    report_frame_budget(root, &shown)
}

fn report_frame_budget(root: &Path, shown: &[TypedKey]) -> Result<bool, String> {
    let frame_budget = budgets::share_within(root, FRAME_BUDGET_ROW)?;
    let frame_at_rank = at_rank(
        &frame_budget,
        &shown.iter().map(TypedKey::to_its_frame).collect::<Vec<_>>(),
    );
    measuring::report_shown_as(
        root,
        FRAME_BUDGET_ROW,
        &format!("{FRAME_BUDGET_ROW}, with the toolbar shown"),
        &measuring::Reported {
            measured: format!(
                "{} in {} within {frame_at_rank:.2} ms",
                frame_budget.count, frame_budget.out_of
            ),
            within: frame_at_rank <= frame_budget.milliseconds,
            budget: share_budget(&frame_budget),
        },
    )
}
