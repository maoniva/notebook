use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;

/// The folder of the scripts counted, one for each interaction, from the repository root.
pub const SCRIPTS_FOLDER: &str = "crates/notebook-test-support/instruction-counts";

const SCRIPT_PROGRAM: &str = "target/release/run-script";

const STEP_STARTS: &str = "notebook_test_support::script::run::instruction_counting::counted_step*";

const STEP_ENDS: &str = "notebook_test_support::script::run::instruction_counting::counted_work*";

const STEP_END_TRIGGER: &str = "desc: Trigger: --dump-after=";

/// Builds the program that runs a script, in release.
pub fn build_script_program(root: &Path) -> Result<(), String> {
    let status = Command::new("cargo")
        .args([
            "build",
            "--locked",
            "--release",
            "-p",
            "notebook-test-support",
        ])
        .args(["--bin", "run-script"])
        .current_dir(root)
        .status()
        .map_err(|error| format!("cargo cannot start: {error}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("building run-script failed: {status}"))
}

/// The interactions counted: the name of each script in [`SCRIPTS_FOLDER`], in order.
pub fn interactions(root: &Path) -> Result<Vec<String>, String> {
    let folder = root.join(SCRIPTS_FOLDER);
    let entries = std::fs::read_dir(&folder)
        .map_err(|error| format!("{SCRIPTS_FOLDER} cannot be read: {error}"))?;
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "script")
        })
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    Ok(names)
}

/// The script that counts `interaction`, whether or not there is one.
pub fn script(root: &Path, interaction: &str) -> PathBuf {
    root.join(SCRIPTS_FOLDER)
        .join(format!("{interaction}.script"))
}

/// Counts each run of each interaction under Callgrind, several at once, one for each processor: the instructions
/// every thread ran inside the script's counted steps, as the dumps Callgrind writes at their ends hold them.
pub fn count_runs(
    root: &Path,
    interactions: &[String],
    runs: usize,
) -> Result<Vec<(String, Vec<u64>)>, String> {
    let jobs = (0..interactions.len())
        .flat_map(|interaction| (0..runs).map(move |run| (interaction, run)));
    let next_job = Mutex::new(jobs);
    let counts = Mutex::new(vec![vec![0; runs]; interactions.len()]);
    let failures = Mutex::new(Vec::new());
    let workers = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((interaction, run)) =
                    next_job.lock().ok().and_then(|mut jobs| jobs.next())
                {
                    let name = &interactions[interaction];
                    match count_one_run(root, name, run) {
                        Ok(count) => {
                            if let Ok(mut counts) = counts.lock() {
                                counts[interaction][run] = count;
                            }
                        }
                        Err(failure) => {
                            if let Ok(mut failures) = failures.lock() {
                                failures.push(failure);
                            }
                        }
                    }
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap_or_default();
    if !failures.is_empty() {
        return Err(failures.join("\n"));
    }
    let counts = counts.into_inner().unwrap_or_default();
    Ok(interactions.iter().cloned().zip(counts).collect())
}

fn count_one_run(root: &Path, interaction: &str, run: usize) -> Result<u64, String> {
    let folder = dumps_folder(root).join(format!("{interaction}-{run}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)
            .map_err(|error| format!("{} cannot be emptied: {error}", folder.display()))?;
    }
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("{} cannot be made: {error}", folder.display()))?;
    let script = script(root, interaction);
    let output = Command::new("valgrind")
        .args(["--tool=callgrind", "--dump-instr=no"])
        .arg(format!("--dump-before={STEP_STARTS}"))
        .arg(format!("--dump-after={STEP_ENDS}"))
        .arg(format!(
            "--callgrind-out-file={}",
            folder.join("callgrind.out").display()
        ))
        .arg(root.join(SCRIPT_PROGRAM))
        .arg(&script)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("valgrind cannot start: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{interaction}: the script failed under Callgrind:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let count = counted_instructions(&folder)?;
    if count == 0 {
        return Err(format!(
            "{interaction}: no step was counted: the script needs \"count instructions from here\" or \
             \"instructions counted from launch\""
        ));
    }
    std::fs::remove_dir_all(&folder)
        .map_err(|error| format!("{} cannot be removed: {error}", folder.display()))?;
    Ok(count)
}

fn dumps_folder(root: &Path) -> PathBuf {
    let checkout = root.file_name().unwrap_or(root.as_os_str());
    Path::new("/var/tmp/notebook-rust/worktrees")
        .join(checkout)
        .join("instruction-counts")
}

fn counted_instructions(folder: &Path) -> Result<u64, String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("{} cannot be read: {error}", folder.display()))?;
    let mut total = 0;
    for entry in entries.filter_map(Result::ok) {
        let text = std::fs::read_to_string(entry.path())
            .map_err(|error| format!("{} cannot be read: {error}", entry.path().display()))?;
        if !text.lines().any(|line| line.starts_with(STEP_END_TRIGGER)) {
            continue;
        }
        let totals = text
            .lines()
            .find_map(|line| line.strip_prefix("totals: "))
            .and_then(|count| count.trim().parse::<u64>().ok())
            .ok_or_else(|| format!("{} holds no totals", entry.path().display()))?;
        total += totals;
    }
    Ok(total)
}
