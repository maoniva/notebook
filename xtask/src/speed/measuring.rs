use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::logs::Log;
use super::statistics::Sorted;
use crate::speed_budgets::{BudgetLimit, NotHeld, SPEED_BUDGETS_FILE, ShareWithin, SpeedBudget};

pub use super::virtual_screen::{RunningProgram, VirtualScreen};

/// The folder under which a measurement keeps its logs when no folder is named, in a folder named after the
/// worktree, so that runs from two worktrees never write into one folder.
pub const LOGS_FOLDERS: &str = "/var/tmp/notebook-rust/speed";

/// Where a measurement in the worktree at `root` keeps its logs when no folder is named.
#[must_use]
pub fn logs_folder(root: &std::path::Path) -> std::path::PathBuf {
    let worktree = root.file_name().unwrap_or(root.as_os_str());
    std::path::Path::new(LOGS_FOLDERS).join(worktree)
}
/// The program measured, as built by [`build_programs`].
pub const DESKTOP_PROGRAM: &str = "target/release/notebook-desktop";
/// The program that times reading on the storage thread.
pub const READING_PROGRAM: &str = "target/release/measure-reading";
/// The program that times saving on the interface thread.
pub const SAVING_PROGRAM: &str = "target/release/measure-saving";
/// The program that times writing a slice of blocks on the storage thread.
pub const SLICE_WRITING_PROGRAM: &str = "target/release/measure-slice-writing";
/// The program that times the note list on the test host.
pub const NOTE_LIST_PROGRAM: &str = "target/release/measure-note-list";
/// The program that times changing the settings the notes are laid out at on the test host.
pub const LAYOUT_SETTINGS_PROGRAM: &str = "target/release/measure-layout-settings";
/// The program that times switching notebooks on the test host.
pub const NOTEBOOK_SWITCHING_PROGRAM: &str = "target/release/measure-notebook-switching";
/// The program that times typing and saving on the test host while a pull is applied.
pub const SAVING_WHILE_PULLING_PROGRAM: &str = "target/release/measure-saving-while-pulling";
/// The program that times searching from the notes sidebar on the test host.
pub const SEARCH_PROGRAM: &str = "target/release/measure-search";
/// The program that times opening and closing the sidebars on the test host.
pub const SIDEBARS_PROGRAM: &str = "target/release/measure-sidebars";
/// The program that times the frames of one animation on the test host.
pub const ANIMATION_PROGRAM: &str = "target/release/measure-animation";
/// The program that times frames in which nothing changed on the test host.
pub const UNCHANGED_FRAMES_PROGRAM: &str = "target/release/measure-unchanged-frames";
/// The program that draws a scenario of frame layers on the graphics card, off the screen.
pub const LAYER_SCENARIOS_PROGRAM: &str = "target/release/measure-layer-scenarios";
/// The program that saves a viewport anchor into a generated library.
pub const ANCHOR_PROGRAM: &str = "target/release/save-viewport-anchor";
const NOTE_ORDER_PROGRAM: &str = "target/release/save-note-order";

/// The variable that names the note order every measurement copies the large generated library in, `written`,
/// `created` or `edited`; with none, the measurements that hold their budgets in each order take one run in each,
/// and the others copy a library that keeps none and opens in the written order.
pub const NOTE_ORDER_VARIABLE: &str = "NOTEBOOK_SPEED_NOTE_ORDER";

/// The note orders a measurement that holds its budget in each order is taken in, by their names for
/// `save-note-order`.
pub const NOTE_ORDERS: [&str; 3] = ["written", "created", "edited"];

const GENERATE_PROGRAM: &str = "target/release/generate-library";
const WAIT_BEFORE_LAUNCH: Duration = Duration::from_millis(1500);

/// Builds the programs a measurement runs, in release.
///
/// `notebook-desktop` is built with part timing on in a cargo call of its own, so that a crate both builds share, such
/// as `interface-kit`, is not built with it for the test host's programs. `measure-layer-scenarios` is built in one of
/// its own too, since it alone needs the graphics card's feature.
pub fn build_programs(root: &Path) -> Result<(), String> {
    build_release_programs(
        root,
        "notebook-desktop",
        Some("part-timing"),
        &["notebook-desktop"],
    )?;
    build_release_programs(
        root,
        "notebook-test-support",
        None,
        &[
            "generate-library",
            "measure-reading",
            "measure-saving",
            "measure-slice-writing",
            "measure-note-list",
            "measure-notebook-switching",
            "measure-layout-settings",
            "measure-search",
            "measure-saving-while-pulling",
            "measure-sidebars",
            "measure-animation",
            "measure-unchanged-frames",
            "save-viewport-anchor",
            "save-note-order",
        ],
    )?;
    build_layer_scenarios_program(root)
}

/// Builds [`LAYER_SCENARIOS_PROGRAM`] in release, with the feature that draws on the graphics card.
pub fn build_layer_scenarios_program(root: &Path) -> Result<(), String> {
    build_release_programs(
        root,
        "notebook-test-support",
        Some("graphics-card"),
        &["measure-layer-scenarios"],
    )
}

/// Builds `programs` of `package` in release, in one cargo call, with `feature` on when there is one.
pub fn build_release_programs(
    root: &Path,
    package: &str,
    feature: Option<&str>,
    programs: &[&str],
) -> Result<(), String> {
    run_to_end(
        Command::new("cargo")
            .args(["build", "--locked", "--release", "-p", package])
            .args(feature.iter().flat_map(|feature| ["--features", feature]))
            .args(programs.iter().flat_map(|program| ["--bin", program]))
            .current_dir(root),
    )
}

/// Runs a measuring program to its end under a quiet lease, writing what it prints to a new log at `log_path`.
pub fn run_into_log(command: &mut Command, log_path: &Path) -> Result<(), String> {
    let log = File::create(log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = QuietLease::acquire()?;
    wait_before_launch();
    run_to_end(command.stdout(log))?;
    quiet.release()
}

/// Runs a command to its end, failing when it fails.
pub fn run_to_end(command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("cannot run {command:?}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?} failed: {status}"))
    }
}

/// Makes `folder` empty, making it when it does not exist.
pub fn empty_folder(folder: &Path) -> Result<(), String> {
    if folder.exists() {
        std::fs::remove_dir_all(folder)
            .map_err(|error| format!("cannot empty {}: {error}", folder.display()))?;
    }
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))
}

/// Copies the large generated library to `path`, making it first if it is missing, replacing any library there with
/// its journal files, and waits until the copy is on disk, then saves into the copy `note_order`, if there is one.
pub fn copy_large_library(
    root: &Path,
    path: &Path,
    note_order: Option<&str>,
) -> Result<(), String> {
    let large_library = large_library(root)?;
    for suffix in ["", "-wal", "-shm"] {
        let old = PathBuf::from(format!("{}{suffix}", path.display()));
        if old.exists() {
            std::fs::remove_file(&old)
                .map_err(|error| format!("cannot remove {}: {error}", old.display()))?;
        }
    }
    std::fs::copy(&large_library, path)
        .and_then(|_| File::open(path)?.sync_all())
        .map_err(|error| {
            format!(
                "cannot copy {} to {}: {error}",
                large_library.display(),
                path.display()
            )
        })?;
    note_order.map_or(Ok(()), |note_order| {
        run_to_end(
            Command::new(root.join(NOTE_ORDER_PROGRAM))
                .arg(path)
                .arg(note_order),
        )
    })
}

/// Saves the viewport anchor of the large generated library at `path` at the start of block `block` of note `note`,
/// so that the next launch opens there with the caret in it.
pub fn save_viewport_anchor(root: &Path, path: &Path, note: u32, block: u32) -> Result<(), String> {
    run_to_end(
        Command::new(root.join(ANCHOR_PROGRAM))
            .arg("large")
            .arg(path)
            .args([note.to_string(), block.to_string()]),
    )
}

fn large_library(root: &Path) -> Result<PathBuf, String> {
    let program = root.join(GENERATE_PROGRAM);
    let output = Command::new(&program)
        .args(["large", "--if-missing"])
        .output()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    if !output.status.success() {
        return Err(format!(
            "{} failed: {}",
            program.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(PathBuf::from(
        String::from_utf8_lossy(&output.stdout).trim_end(),
    ))
}

/// Waits long enough that the virtual screen has finished with the program launched before.
pub fn wait_before_launch() {
    thread::sleep(WAIT_BEFORE_LAUNCH);
}

/// Drops the kernel's page cache, so the next launch reads the program and its libraries from disk, as after a
/// reboot.
pub fn drop_page_cache() -> Result<(), String> {
    run_to_end(Command::new("sudo").args([
        "-n",
        "sh",
        "-c",
        "sync && echo 3 > /proc/sys/vm/drop_caches",
    ]))
}

/// The wall clock in milliseconds since 1970.
pub fn unix_milliseconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64() * 1000.0)
}

/// Whether a measurement's budgets passed: each within, or over a budget recorded as not held. Only a budget's report
/// makes one, so a measurement cannot pass without being held to a budget.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    passes: bool,
}

impl Verdict {
    /// Passes when every one of the verdicts passes, and fails when there are none.
    pub fn all(verdicts: impl IntoIterator<Item = Self>) -> Self {
        let mut any = false;
        let mut passes = true;
        for verdict in verdicts {
            any = true;
            passes &= verdict.passes;
        }
        Self {
            passes: any && passes,
        }
    }

    /// Passes when any one of the verdicts passes, and fails when there are none.
    pub fn any(verdicts: impl IntoIterator<Item = Self>) -> Self {
        Self {
            passes: verdicts.into_iter().any(|verdict| verdict.passes),
        }
    }

    /// Whether it passes.
    pub const fn passes(self) -> bool {
        self.passes
    }
}

/// Reports the times of each `line` in `log`, in milliseconds, as a table and against the budget for a share of them.
pub fn report_times_of_every(
    line: &str,
    log: &Log,
    budget: &SpeedBudget<ShareWithin>,
) -> Result<Verdict, String> {
    let times = Sorted::new(
        log.values_of_every(line, &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    Ok(report_times(line, &times, budget))
}

/// Reports `times` of `what`, in milliseconds, as a table and against the budget for a share of them.
pub fn report_times(what: &str, times: &Sorted, budget: &SpeedBudget<ShareWithin>) -> Verdict {
    let limit = budget.limit;
    let at_rank = times.at_rank(limit.fraction());
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    println!(
        "| {what} | {} | {:.3} | {at_rank:.3} | {:.3} |\n",
        times.count(),
        times.median(),
        times.largest()
    );
    report_against_budget(
        budget,
        &format!("{} in {} within {at_rank:.3} ms", limit.count, limit.out_of),
        (times.count() > 0).then_some(at_rank),
    )
}

/// Prints how a measurement, written as `measured_words`, compares with its budget, which decides whether it is
/// within it.
pub fn report_against_budget<Limit: BudgetLimit>(
    budget: &SpeedBudget<Limit>,
    measured_words: &str,
    measured: Limit::Measured,
) -> Verdict {
    report_shown_as(budget, budget.name, measured_words, measured)
}

/// As `report_against_budget`, printing the measurement under another name than its budget's.
pub fn report_shown_as<Limit: BudgetLimit>(
    budget: &SpeedBudget<Limit>,
    shown_as: &str,
    measured_words: &str,
    measured: Limit::Measured,
) -> Verdict {
    let within = budget.limit.holds(measured);
    let limit = budget.limit.words();
    match (within, budget.not_held) {
        (true, None) => println!("{shown_as}: {measured_words}, within {limit}"),
        (false, None) => println!("{shown_as}: {measured_words}, over the budget of {limit}"),
        (false, Some(NotHeld { issue, not_yet_row })) => println!(
            "{shown_as}: {measured_words}, over the budget of {limit}, not held, #{issue} (docs/not-yet.md, \
             \"{not_yet_row}\")"
        ),
        (true, Some(NotHeld { issue, not_yet_row })) => println!(
            "{shown_as}: {measured_words}, within {limit}, though {SPEED_BUDGETS_FILE} records it as not held, \
             #{issue} (docs/not-yet.md, \"{not_yet_row}\"); once it holds in three runs, take its record of not held \
             out of {SPEED_BUDGETS_FILE} and say so on #{issue}"
        ),
    }
    Verdict {
        passes: within || budget.not_held.is_some(),
    }
}

/// A `livetree` quiet lease, which keeps every agent's heavy and medium jobs off the machine while it is held.
pub struct QuietLease {
    released: bool,
}

impl QuietLease {
    /// Waits for the lease and takes it, for this process.
    pub fn acquire() -> Result<Self, String> {
        run_to_end(
            Command::new("livetree")
                .args(["quiet", "acquire", "--pid", &std::process::id().to_string()])
                .stdout(Stdio::null()),
        )?;
        Ok(Self { released: false })
    }

    /// Gives the lease back.
    pub fn release(mut self) -> Result<(), String> {
        self.released = true;
        give_back_quiet_lease()
    }
}

impl Drop for QuietLease {
    fn drop(&mut self) {
        if !self.released {
            give_back_quiet_lease().unwrap_or_else(|message| eprintln!("{message}"));
        }
    }
}

fn give_back_quiet_lease() -> Result<(), String> {
    run_to_end(
        Command::new("livetree")
            .args(["quiet", "release", "--pid", &std::process::id().to_string()])
            .stdout(Stdio::null()),
    )
}
