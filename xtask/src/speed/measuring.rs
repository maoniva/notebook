use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::logs::LAUNCH_STARTED;

/// Where a measurement keeps its logs when no folder is named, under the worktree's root, so that runs from two
/// worktrees never write into one folder.
pub const LOGS_FOLDER: &str = "target/speed";
/// The program measured, as built by [`build_programs`].
pub const DESKTOP_PROGRAM: &str = "target/release/notebook-desktop";
/// The program that times reading on the storage thread.
pub const READING_PROGRAM: &str = "target/release/measure-reading";
/// The program that times saving on the interface thread.
pub const SAVING_PROGRAM: &str = "target/release/measure-saving";
/// The program that saves a viewport anchor into a generated library.
pub const ANCHOR_PROGRAM: &str = "target/release/save-viewport-anchor";
/// The size of the virtual monitor, larger than the program's window of 1200 by 900, so that the window keeps its
/// size.
pub const SCREEN_SIZE: &str = "1920x1080";
const SCREEN_MIDDLE: &str = "960,540,1920,1080";
const WAYLAND_DISPLAY: &str = "notebook-speed";
/// Where each session's runtime folder is made, one for each measuring process: a short path, since a Wayland
/// socket's path must fit in 108 bytes, and a worktree's path can be long.
const RUNTIME_FOLDERS: &str = "/var/tmp/notebook-rust/speed-runtime";
const INPUT_PROGRAM: &str = "tools/remote-desktop-input.py";
const LONGEST_WAIT_FOR_THE_SHELL: Duration = Duration::from_secs(30);
const WAIT_FOR_THE_SHELL_TO_SETTLE: Duration = Duration::from_secs(8);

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

/// A GNOME Shell of the measurement's own, headless on a virtual monitor drawn by the graphics card, on a session bus
/// of its own, which ends when this is dropped. The program runs in it as a Wayland window, on the graphics card,
/// with caches of its own that [`Self::empty_caches`] empties.
pub struct VirtualScreen {
    input: Option<RemoteInput>,
    input_program: PathBuf,
    shell: Child,
    bus: Child,
    bus_address: String,
    runtime_folder: PathBuf,
    cache_folder: PathBuf,
}

impl VirtualScreen {
    /// Starts the session bus and GNOME Shell, with their folders under `folder`, waits until the shell has
    /// settled, and closes the overview it opens with, through the input of `tools/remote-desktop-input.py`.
    pub fn start(root: &Path, folder: &Path) -> Result<Self, String> {
        let session_folder = folder.join("session");
        let runtime_folder = PathBuf::from(RUNTIME_FOLDERS).join(std::process::id().to_string());
        empty_folder(&runtime_folder)?;
        empty_folder(&session_folder)?;
        make_private_folder(&runtime_folder)?;
        let folders = [
            ("XDG_RUNTIME_DIR", runtime_folder.clone()),
            ("XDG_CONFIG_HOME", session_folder.join("config")),
            ("XDG_DATA_HOME", session_folder.join("data")),
            ("XDG_CACHE_HOME", session_folder.join("cache")),
        ];
        let (bus, bus_address) = start_session_bus(&folders)?;
        let mut session_environment = folders.to_vec();
        session_environment.push(("DBUS_SESSION_BUS_ADDRESS", PathBuf::from(&bus_address)));
        run_to_end(
            Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "enable-hot-corners",
                    "false",
                ])
                .envs(session_environment.clone()),
        )?;
        let log = File::create(session_folder.join("gnome-shell.log"))
            .map_err(|error| format!("cannot make the GNOME Shell log: {error}"))?;
        let shell = Command::new("gnome-shell")
            .args(["--wayland", "--headless", "--no-x11"])
            .args([
                "--virtual-monitor",
                SCREEN_SIZE,
                "--wayland-display",
                WAYLAND_DISPLAY,
            ])
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .envs(session_environment)
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .map_err(|error| format!("cannot start gnome-shell: {error}"))?;
        wait_until_settled(&runtime_folder)?;
        let input_program = root.join(INPUT_PROGRAM);
        RemoteInput::start(&input_program, &bus_address)?.send("keys Escape sleep1")?;
        Ok(Self {
            input: None,
            input_program,
            shell,
            bus,
            bus_address,
            cache_folder: folder.join("program-cache"),
            runtime_folder,
        })
    }
}

fn start_session_bus(folders: &[(&str, PathBuf)]) -> Result<(Child, String), String> {
    let mut bus = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .envs(folders.iter().cloned())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start dbus-daemon: {error}"))?;
    let address = first_line(&mut bus, "dbus-daemon did not say its address")?;
    Ok((bus, address))
}

fn wait_until_settled(runtime_folder: &Path) -> Result<(), String> {
    let socket = runtime_folder.join(WAYLAND_DISPLAY);
    let deadline = std::time::Instant::now() + LONGEST_WAIT_FOR_THE_SHELL;
    while !socket.exists() {
        if std::time::Instant::now() > deadline {
            return Err(format!(
                "GNOME Shell made no Wayland display in {} s",
                LONGEST_WAIT_FOR_THE_SHELL.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(WAIT_FOR_THE_SHELL_TO_SETTLE);
    Ok(())
}

impl VirtualScreen {
    /// Empties the program's caches, its kept pipelines and the driver's shaders, as an install leaves them.
    pub fn empty_caches(&self) -> Result<(), String> {
        empty_folder(&self.cache_folder)
    }

    /// Sends the session one command of input, as `tools/remote-desktop-input.py` reads them, and waits until it
    /// is done.
    ///
    /// The first command starts the input's one session, which should come once the program's window is open: a
    /// session started before it reached the window with its keys but never with its wheel.
    pub fn send_input(&mut self, command: &str) -> Result<(), String> {
        if self.input.is_none() {
            self.input = Some(RemoteInput::start(&self.input_program, &self.bus_address)?);
        }
        self.input
            .as_mut()
            .ok_or("the input did not start")?
            .send(command)
    }

    /// Presses Escape, which closes the overview if the shell opened it again when the window appeared and
    /// otherwise reaches the program, which does nothing with it while scrolling, and moves the pointer to the middle
    /// of the screen, over the program's window, so that the wheel turns there.
    pub fn point_at_the_window(&mut self) -> Result<(), String> {
        self.send_input(&format!("keys Escape sleep1 pointer{SCREEN_MIDDLE}"))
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
            .env_remove("DISPLAY")
            .env("WAYLAND_DISPLAY", WAYLAND_DISPLAY)
            .env("XDG_RUNTIME_DIR", &self.runtime_folder)
            .env("DBUS_SESSION_BUS_ADDRESS", &self.bus_address)
            .env("XDG_CACHE_HOME", &self.cache_folder)
            .env(
                "MESA_SHADER_CACHE_DIR",
                self.cache_folder.join("mesa_shader_cache"),
            )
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
        drop(self.input.take());
        for process in [&mut self.shell, &mut self.bus] {
            process.kill().unwrap_or_default();
            process.wait().map(|_| ()).unwrap_or_default();
        }
        std::fs::remove_dir_all(&self.runtime_folder).unwrap_or_default();
    }
}

/// Input to the GNOME Shell of a [`VirtualScreen`], one `RemoteDesktop` session for the whole of it, since a new
/// session's devices reach a window only once they have moved in it.
struct RemoteInput {
    process: Child,
    stdin: ChildStdin,
    replies: BufReader<ChildStdout>,
}

impl RemoteInput {
    fn start(program: &Path, bus_address: &str) -> Result<Self, String> {
        let mut process = Command::new("python3")
            .arg(program)
            .arg("--lines")
            .env("DBUS_SESSION_BUS_ADDRESS", bus_address)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("cannot start {INPUT_PROGRAM}: {error}"))?;
        let stdin = process
            .stdin
            .take()
            .ok_or("the input has no standard input")?;
        let stdout = process
            .stdout
            .take()
            .ok_or("the input has no standard output")?;
        Ok(Self {
            process,
            stdin,
            replies: BufReader::new(stdout),
        })
    }

    /// Sends one command, as `tools/remote-desktop-input.py` reads them, and waits until it is done.
    pub fn send(&mut self, command: &str) -> Result<(), String> {
        writeln!(self.stdin, "{command}")
            .and_then(|()| self.stdin.flush())
            .map_err(|error| format!("cannot send {command:?} to the input: {error}"))?;
        let mut reply = String::new();
        match self.replies.read_line(&mut reply) {
            Ok(length) if length > 0 && reply.trim_end() == "done" => Ok(()),
            _ => Err(format!("the input did not do {command:?}")),
        }
    }
}

impl Drop for RemoteInput {
    fn drop(&mut self) {
        self.process.kill().unwrap_or_default();
        self.process.wait().map(|_| ()).unwrap_or_default();
    }
}

fn first_line(process: &mut Child, failure: &str) -> Result<String, String> {
    let mut line = String::new();
    let read = process
        .stdout
        .take()
        .map(|stdout: ChildStdout| BufReader::new(stdout).read_line(&mut line));
    if matches!(read, Some(Ok(length)) if length > 0) {
        Ok(line.trim().to_owned())
    } else {
        process.kill().unwrap_or_default();
        Err(failure.to_owned())
    }
}

fn make_private_folder(folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)))
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))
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
