use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::logs::LAUNCH_STARTED;

/// Where a measurement keeps its logs when no folder is named.
pub const LOGS_FOLDER: &str = "/var/tmp/notebook-rust/speed";
/// The program measured, as built by [`build_programs`].
pub const DESKTOP_PROGRAM: &str = "target/release/notebook-desktop";
/// The program that times reading on the storage thread.
pub const READING_PROGRAM: &str = "target/release/measure-reading";
/// The program that times saving on the interface thread.
pub const SAVING_PROGRAM: &str = "target/release/measure-saving";
/// The program that saves a viewport anchor into a generated library.
pub const ANCHOR_PROGRAM: &str = "target/release/save-viewport-anchor";
/// The size of the virtual screen, which is the size of the program's window.
pub const SCREEN_SIZE: &str = "1200x900";

const GENERATE_PROGRAM: &str = "target/release/generate-library";
const WAIT_BEFORE_LAUNCH: Duration = Duration::from_millis(1500);
const LONGEST_WAIT_FOR_A_FRAME: Duration = Duration::from_secs(10);

/// Builds the programs a measurement runs, in release.
pub fn build_programs(root: &Path) -> Result<(), String> {
    run_to_end(
        Command::new("cargo")
            .args(["build", "--locked", "--release"])
            .args(["-p", "notebook-desktop", "-p", "notebook-test-support"])
            .args([
                "--bin",
                "notebook-desktop",
                "--bin",
                "generate-library",
                "--bin",
                "measure-reading",
                "--bin",
                "measure-saving",
                "--bin",
                "save-viewport-anchor",
            ])
            .current_dir(root),
    )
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
/// its journal files, and waits until the copy is on disk.
pub fn copy_large_library(root: &Path, path: &Path) -> Result<(), String> {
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

/// Prints how a measurement compares with its budget, and returns whether it is within it.
pub fn report_against_budget(row: &str, measured: &str, within: bool, budget: &str) -> bool {
    if within {
        println!("{row}: {measured}, within {budget}");
    } else {
        println!("{row}: {measured}, over the budget of {budget}");
    }
    within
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

/// An X server of the measurement's own with no screen behind it, which ends when this is dropped.
pub struct VirtualScreen {
    server: Child,
    display: String,
}

impl VirtualScreen {
    /// Starts the X server on a free display number.
    pub fn start() -> Result<Self, String> {
        let mut server = Command::new("Xvfb")
            .args([
                "-displayfd",
                "1",
                "-screen",
                "0",
                &format!("{SCREEN_SIZE}x24"),
                "-nolisten",
                "tcp",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot start Xvfb: {error}"))?;
        let mut number = String::new();
        let read = server
            .stdout
            .take()
            .map(|stdout: ChildStdout| BufReader::new(stdout).read_line(&mut number));
        if !matches!(read, Some(Ok(length)) if length > 0) {
            server.kill().unwrap_or_default();
            return Err("Xvfb did not say which display it took".to_owned());
        }
        Ok(Self {
            server,
            display: format!(":{}", number.trim()),
        })
    }

    /// The display, as `DISPLAY` names it.
    pub fn display(&self) -> &str {
        &self.display
    }

    /// Launches the program on `library` and writes its frame log to `log`, starting with the wall clock just
    /// before the launch.
    pub fn launch(
        &self,
        root: &Path,
        library: &Path,
        log: &Path,
    ) -> Result<RunningProgram, String> {
        let log_file =
            File::create(log).map_err(|error| format!("cannot make {}: {error}", log.display()))?;
        let log_file = Arc::new(Mutex::new(log_file));
        let mut command = Command::new(root.join(DESKTOP_PROGRAM));
        command
            .arg(library)
            .env_remove("WAYLAND_DISPLAY")
            .env("DISPLAY", &self.display)
            .env("NOTEBOOK_FRAME_LOG", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let launch_started = unix_milliseconds();
        let mut program = command
            .spawn()
            .map_err(|error| format!("cannot start {DESKTOP_PROGRAM}: {error}"))?;
        write_line(
            &log_file,
            &format!("{LAUNCH_STARTED}: unix_ms={launch_started:.3}"),
        )?;
        let stderr = program
            .stderr
            .take()
            .ok_or("the program has no standard error")?;
        let frames = Arc::new(AtomicU64::new(0));
        let (first_frame, first_frame_seen) = mpsc::channel();
        let counted = Arc::clone(&frames);
        let copied_into = Arc::clone(&log_file);
        let copier = thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                write_line(&copied_into, &line).unwrap_or_default();
                if is_presented_frame(&line) && counted.fetch_add(1, Ordering::SeqCst) == 0 {
                    first_frame.send(()).unwrap_or_default();
                }
            }
        });
        Ok(RunningProgram {
            program,
            log_file,
            frames,
            first_frame_seen,
            copier: Some(copier),
        })
    }

    /// Launches the program on `library`, waits for its first frame and stops it.
    pub fn launch_until_first_frame(
        &self,
        root: &Path,
        library: &Path,
        log: &Path,
    ) -> Result<(), String> {
        let program = self.launch(root, library, log)?;
        program.wait_for_first_frame()?;
        program.stop();
        Ok(())
    }
}

fn is_presented_frame(line: &str) -> bool {
    line.starts_with("frame ") && line.contains(" presented:")
}

impl Drop for VirtualScreen {
    fn drop(&mut self) {
        self.server.kill().unwrap_or_default();
        self.server.wait().map(|_| ()).unwrap_or_default();
    }
}

/// The program, running on a virtual screen, with its frame log being copied into a file.
pub struct RunningProgram {
    program: Child,
    log_file: Arc<Mutex<File>>,
    frames: Arc<AtomicU64>,
    first_frame_seen: Receiver<()>,
    copier: Option<JoinHandle<()>>,
}

impl RunningProgram {
    /// Waits until the program has presented its first frame.
    pub fn wait_for_first_frame(&self) -> Result<(), String> {
        self.first_frame_seen
            .recv_timeout(LONGEST_WAIT_FOR_A_FRAME)
            .map_err(|_timeout| {
                format!(
                    "the program presented no frame in {} s",
                    LONGEST_WAIT_FOR_A_FRAME.as_secs()
                )
            })
    }

    /// Writes a line of the measurement's own into the program's log.
    pub fn write_to_log(&self, line: &str) -> Result<(), String> {
        write_line(&self.log_file, line)
    }

    /// How many frames the program has presented.
    pub fn presented_frames(&self) -> u64 {
        self.frames.load(Ordering::SeqCst)
    }

    /// Stops the program and waits until its whole log is in the file.
    pub fn stop(mut self) {
        self.end();
    }

    fn end(&mut self) {
        self.program.kill().unwrap_or_default();
        self.program.wait().map(|_| ()).unwrap_or_default();
        if let Some(copier) = self.copier.take() {
            copier.join().unwrap_or_default();
        }
    }
}

impl Drop for RunningProgram {
    fn drop(&mut self) {
        self.end();
    }
}

fn write_line(log_file: &Mutex<File>, line: &str) -> Result<(), String> {
    let mut log_file = log_file.lock().unwrap_or_else(PoisonError::into_inner);
    writeln!(log_file, "{line}").map_err(|error| format!("cannot write a log: {error}"))
}
