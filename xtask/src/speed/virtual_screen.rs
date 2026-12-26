use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::logs::{LAUNCH_STARTED, WALL_CLOCK};
use super::measuring::{DESKTOP_PROGRAM, empty_folder, run_to_end, unix_milliseconds};

/// The size of the virtual monitor, larger than the program's window of 1200 by 900, so that the window keeps its
/// size.
pub const SCREEN_SIZE: &str = "1920x1080";
const SCREEN_MIDDLE: &str = "960,540,1920,1080";
const WAYLAND_DISPLAY: &str = "notebook-speed";
const SHORT_RUNTIME_FOLDERS: &str = "/var/tmp/notebook-rust/speed-runtime";
const INPUT_PROGRAM: &str = "tools/remote-desktop-input.py";
const LONGEST_WAIT_FOR_THE_SHELL: Duration = Duration::from_secs(30);
const WAIT_FOR_THE_SHELL_TO_SETTLE: Duration = Duration::from_secs(8);
const LONGEST_WAIT_FOR_A_FRAME: Duration = Duration::from_secs(10);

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
    data_home: PathBuf,
    program_environment: Vec<(String, String)>,
    program_arguments: Vec<String>,
}

impl VirtualScreen {
    /// Starts the session bus and GNOME Shell, with their folders under `folder`, waits until the shell has
    /// settled, and closes the overview it opens with, through the input of `tools/remote-desktop-input.py`.
    pub fn start(root: &Path, folder: &Path) -> Result<Self, String> {
        let session_folder = folder.join("session");
        let runtime_folder =
            PathBuf::from(SHORT_RUNTIME_FOLDERS).join(std::process::id().to_string());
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
            data_home: folder.join("program-data"),
            program_environment: Vec::new(),
            program_arguments: Vec::new(),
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
    /// Empties the program's cache folder and the driver's shader cache, as an install leaves them.
    pub fn empty_caches(&self) -> Result<(), String> {
        empty_folder(&self.cache_folder)
    }

    /// Adds `environment` to the environment of each program launched from now on, in place of what was added
    /// before.
    pub fn set_program_environment(&mut self, environment: Vec<(String, String)>) {
        self.program_environment = environment;
    }

    /// Gives `arguments` after the library to each program launched from now on, in place of those given before.
    pub fn set_program_arguments(&mut self, arguments: Vec<String>) {
        self.program_arguments = arguments;
    }

    /// Ends the input's session, so that the next command starts one on the window open then: for a program
    /// launched again.
    pub fn end_input(&mut self) {
        self.input = None;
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
            .args(&self.program_arguments)
            .env_remove("DISPLAY")
            .env("WAYLAND_DISPLAY", WAYLAND_DISPLAY)
            .env("XDG_RUNTIME_DIR", &self.runtime_folder)
            .env("DBUS_SESSION_BUS_ADDRESS", &self.bus_address)
            .env("XDG_CACHE_HOME", &self.cache_folder)
            .env("XDG_DATA_HOME", &self.data_home)
            .env(
                "MESA_SHADER_CACHE_DIR",
                self.cache_folder.join("mesa_shader_cache"),
            )
            .env("NOTEBOOK_FRAME_LOG", "1")
            .envs(self.program_environment.iter().cloned())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let launch_started = unix_milliseconds();
        let mut program = command
            .spawn()
            .map_err(|error| format!("cannot start {DESKTOP_PROGRAM}: {error}"))?;
        write_line(
            &log_file,
            &format!("{LAUNCH_STARTED}: {WALL_CLOCK}={launch_started:.3}"),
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
