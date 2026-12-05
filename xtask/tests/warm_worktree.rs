use crate::git_environment::in_folder_repository;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::time::{Duration, Instant};

const COPIED_TARGET: [&str; 9] = [
    ".warm-worktree-lock",
    "debug/.cargo-lock",
    "debug/.fingerprint/notebook-0123456789abcdef/lib-notebook",
    "debug/deps/libnotebook-0123456789abcdef.rlib",
    "debug/incremental/notebook-1/s-1/query-cache.bin",
    "release/.cargo-lock",
    "release/.fingerprint/notebook-0123456789abcdef/lib-notebook",
    "release/deps/libnotebook-0123456789abcdef.rlib",
    "release/incremental/notebook-1/s-1/query-cache.bin",
];

struct Scratch {
    folder: PathBuf,
    source_target: PathBuf,
    worktree: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Option<Self> {
        let folder = PathBuf::from(format!(
            "/var/tmp/notebook-rust/tests/xtask/warm-worktree-{name}-{}",
            std::process::id()
        ));
        let _gone = fs::remove_dir_all(&folder);
        let source_target = folder.join("primary/target");
        for profile in ["debug", "release"] {
            stand_in_profile(&source_target.join(profile));
        }
        let worktree = folder.join("worktree");
        fs::create_dir_all(&worktree).expect("a worktree folder");
        let initialised = in_folder_repository(&mut Command::new("git"))
            .args(["init", "--quiet"])
            .current_dir(&worktree)
            .status()
            .expect("git runs");
        assert!(initialised.success());
        if !reflink_copies_work(&folder) {
            eprintln!("skipped: {} cannot make a reflink copy", folder.display());
            return None;
        }
        Some(Self {
            folder,
            source_target,
            worktree,
        })
    }

    fn warm(&self) -> Output {
        self.warm_command().output().expect("the script runs")
    }

    fn start_warming(&self, output_name: &str) -> (Child, PathBuf) {
        let output_path = self.folder.join(output_name);
        let output_file = File::create(&output_path).expect("an output file");
        let run = self
            .warm_command()
            .stdout(Stdio::from(output_file))
            .stderr(Stdio::inherit())
            .spawn()
            .expect("the script starts");
        (run, output_path)
    }

    fn warm_command(&self) -> Command {
        let mut command = Command::new("sh");
        in_folder_repository(&mut command)
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/warm-worktree.sh"))
            .arg("--source")
            .arg(&self.source_target)
            .current_dir(&self.worktree);
        command
    }

    fn destination_target(&self) -> PathBuf {
        self.worktree.join("target")
    }

    fn hold_source_lock(&self) -> (Child, ChildStdin) {
        let lock_path = self.source_target.join("debug/.cargo-lock");
        let mut holder = Command::new("flock")
            .arg(&lock_path)
            .arg("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("flock runs");
        let release = holder.stdin.take().expect("the holder's input");
        wait_until("the build lock is held", || {
            !Command::new("flock")
                .arg("--nonblock")
                .arg(&lock_path)
                .arg("true")
                .status()
                .expect("flock runs")
                .success()
        });
        (holder, release)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _gone = fs::remove_dir_all(&self.folder);
    }
}

fn stand_in_profile(profile: &Path) {
    let files = [
        ".cargo-lock",
        ".fingerprint/notebook-0123456789abcdef/lib-notebook",
        "deps/libnotebook-0123456789abcdef.rlib",
        "incremental/notebook-1/s-1/query-cache.bin",
    ];
    for file in files {
        let path = profile.join(file);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a profile folder");
        fs::write(&path, file).expect("a build file");
    }
}

fn reflink_copies_work(folder: &Path) -> bool {
    let probe = folder.join("reflink-probe");
    fs::write(&probe, "probe").expect("a probe file");
    Command::new("cp")
        .arg("--reflink=always")
        .arg(&probe)
        .arg(folder.join("reflink-probe-copy"))
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn files_under(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).expect("a folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(folder).expect("under the folder");
                found.push(relative.display().to_string());
            }
        }
    }
    found.sort();
    found
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "{what} never happened"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_for_line(output_path: &Path, line: &str) {
    wait_until(line, || {
        fs::read_to_string(output_path).is_ok_and(|output| output.contains(line))
    });
}

fn succeeded(mut run: Child) -> bool {
    run.wait().expect("the script ends").success()
}

#[test]
fn each_build_folder_of_the_source_is_copied_into_the_worktree() {
    let Some(scratch) = Scratch::new("copied") else {
        return;
    };

    let run = scratch.warm();

    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(files_under(&scratch.destination_target()), COPIED_TARGET);
}

#[test]
fn a_warming_folder_left_by_a_run_that_stopped_is_removed_and_the_copy_made() {
    let Some(scratch) = Scratch::new("leftover") else {
        return;
    };
    let leftover = scratch.destination_target().join("debug.warming");
    fs::create_dir_all(leftover.join("incremental/notebook-1")).expect("a leftover folder");
    fs::write(leftover.join("incremental/notebook-1/half"), "half").expect("a leftover file");

    let run = scratch.warm();

    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains(&format!(
        "warm-worktree: removed {}, left by a run that stopped\n",
        leftover.display()
    )));
    assert_eq!(files_under(&scratch.destination_target()), COPIED_TARGET);
}

#[test]
fn a_second_run_waits_for_the_first_and_then_finds_the_folders_there() {
    let Some(scratch) = Scratch::new("two-runs") else {
        return;
    };
    let (mut holder, release) = scratch.hold_source_lock();
    let (first, first_output) = scratch.start_warming("first-output");
    wait_for_line(&first_output, "waiting for any build there to finish");
    let (second, second_output) = scratch.start_warming("second-output");
    wait_for_line(
        &second_output,
        &format!(
            "warm-worktree: another run is warming {}; waiting for it\n",
            scratch.destination_target().display()
        ),
    );

    drop(release);
    holder.wait().expect("the holder ends");

    assert!(succeeded(first));
    assert!(succeeded(second));
    assert_eq!(files_under(&scratch.destination_target()), COPIED_TARGET);
}

#[test]
fn a_build_folder_a_build_made_during_the_copy_is_kept() {
    let Some(scratch) = Scratch::new("made-during") else {
        return;
    };
    let (mut holder, release) = scratch.hold_source_lock();
    let (run, output) = scratch.start_warming("output");
    wait_for_line(&output, "waiting for any build there to finish");
    let made_by_build = scratch.destination_target().join("debug/made-by-a-build");
    fs::create_dir_all(made_by_build.parent().expect("a parent")).expect("a build folder");
    fs::write(&made_by_build, "built").expect("a build file");

    drop(release);
    holder.wait().expect("the holder ends");

    assert!(succeeded(run));
    let debug = scratch.destination_target().join("debug");
    assert!(
        fs::read_to_string(&output)
            .expect("the output")
            .contains(&format!(
                "warm-worktree: a build made {} during the copy; kept it\n",
                debug.display()
            ))
    );
    assert_eq!(
        files_under(&scratch.destination_target()),
        [
            ".warm-worktree-lock",
            "debug/made-by-a-build",
            "release/.cargo-lock",
            "release/.fingerprint/notebook-0123456789abcdef/lib-notebook",
            "release/deps/libnotebook-0123456789abcdef.rlib",
            "release/incremental/notebook-1/s-1/query-cache.bin",
        ]
    );
}
