use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::git_environment::in_folder_repository;

const WORKTREE_FOLDERS: &str = "/var/tmp/notebook-rust/worktrees";
const HOLDS_THE_CLOCK: &str =
    "echo 'clock held' >> \"$calls\"\ncat\necho 'clock let go' >> \"$calls\"";

struct StandIns {
    root: PathBuf,
}

impl StandIns {
    fn new(name: &str) -> Self {
        let stand_ins = Self {
            root: crate::scratch::test_folder(&format!("speed-runs-{name}")),
        };
        stand_ins.remove();
        stand_ins.program("bin/cargo", ":");
        stand_ins.program("bin/livetree", "echo \"livetree $1 $2\" >> \"$calls\"");
        stand_ins.program("bin/powerprofilesctl", HOLDS_THE_CLOCK);
        stand_ins.program(
            "target/release/generate-library",
            "echo library > \"$root/large.sqlite\"\necho \"$root/large.sqlite\"",
        );
        stand_ins.program("target/release/save-viewport-anchor", ":");
        stand_ins.program(
            "target/release/measure-saving",
            "echo 'measured saving' >> \"$calls\"\nyes 'save: ms=0.600 blocks=3' | head -n 20",
        );
        stand_ins.program(
            "target/release/measure-unchanged-frames",
            "echo 'measured unchanged frames' >> \"$calls\"\nyes 'unchanged frame: ms=0.080' | head -n 20",
        );
        stand_ins
    }

    fn program(&self, path: &str, shell: &str) {
        let program = self.root.join(path);
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(
            &program,
            format!(
                "#!/bin/sh\nroot={0}\ncalls={0}/calls\n{shell}\n",
                self.root.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn speed(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        in_folder_repository(&mut command)
            .arg("speed")
            .args(arguments)
            .current_dir(&self.root)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.root.join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .env_remove("NOTEBOOK_SPEED_NOTE_ORDER");
        command
    }

    fn measured(&self, arguments: &[&str]) -> Output {
        self.speed(arguments).output().unwrap()
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.root.join("calls")).unwrap_or_default()
    }

    fn worktree_folder(&self) -> PathBuf {
        Path::new(WORKTREE_FOLDERS).join(self.root.file_name().unwrap())
    }

    fn runs(&self) -> Vec<PathBuf> {
        let mut runs: Vec<PathBuf> = fs::read_dir(self.worktree_folder().join("speed"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        runs.sort();
        runs
    }

    fn earlier_run(&self, name: &str) {
        let folder = self.worktree_folder().join("speed").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("kept"), "").unwrap();
    }

    fn remove(&self) {
        for folder in [&self.root, &self.worktree_folder()] {
            if folder.exists() {
                fs::remove_dir_all(folder).unwrap();
            }
        }
    }
}

fn printed(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_run_of_two_measurements_takes_the_quiet_lease_once_and_holds_the_clock_for_both() {
    let stand_ins = StandIns::new("one-lease");

    let output = stand_ins.measured(&["saving", "unchanged-frame"]);

    assert!(output.status.success(), "{}", printed(&output));
    assert_eq!(
        stand_ins.calls(),
        "livetree quiet acquire\nclock held\nmeasured saving\nmeasured unchanged frames\n\
         livetree quiet release\nclock let go\n"
    );
    stand_ins.remove();
}

#[test]
fn a_run_that_cannot_hold_the_clock_measures_nothing_and_gives_the_lease_back() {
    let stand_ins = StandIns::new("no-clock");
    stand_ins.program("bin/powerprofilesctl", "exit 1");

    let output = stand_ins.measured(&["saving"]);

    assert!(!output.status.success());
    assert_eq!(
        printed(&output),
        "cannot measure: powerprofilesctl does not hold the performance profile, so the processor's clock would \
         drift\n"
    );
    assert_eq!(
        stand_ins.calls(),
        "livetree quiet acquire\nlivetree quiet release\n"
    );
    assert!(!stand_ins.worktree_folder().join("speed").exists());
    stand_ins.remove();
}

#[test]
fn a_killed_run_lets_the_clock_go() {
    let stand_ins = StandIns::new("killed");
    stand_ins.program(
        "target/release/measure-saving",
        "echo 'measured saving' >> \"$calls\"\nexec sleep 5",
    );
    let mut run = stand_ins
        .speed(&["saving"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for_call(&stand_ins, "measured saving");

    run.kill().unwrap();
    run.wait().unwrap();

    wait_for_call(&stand_ins, "clock let go");
    stand_ins.remove();
}

fn wait_for_call(stand_ins: &StandIns, call: &str) {
    let started = Instant::now();
    while !stand_ins.calls().contains(call) {
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "no {call} in {}",
            stand_ins.calls()
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_run_keeps_its_logs_beside_an_earlier_run_s_and_not_the_library_it_measured_on() {
    let stand_ins = StandIns::new("kept-logs");
    stand_ins.earlier_run("20260101-120000-7");

    let output = stand_ins.measured(&["saving"]);

    let runs = stand_ins.runs();
    assert_eq!(runs.len(), 2);
    assert!(runs[0].join("kept").is_file());
    let mut files: Vec<_> = fs::read_dir(runs[1].join("saving"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    files.sort();
    assert_eq!(files, ["other-work.log", "saving.log"]);
    assert!(printed(&output).ends_with(&format!("\nLogs: {}\n", runs[1].display())));
    let reported = stand_ins.measured(&["saving", "--logs", &runs[1].display().to_string()]);
    assert!(printed(&reported).contains("| 20 | 0.60 | 0.60 | 0.60 | 0.60 |"));
    stand_ins.remove();
}

#[test]
fn a_measurement_taken_beside_heavy_other_work_says_so_and_one_beside_light_work_does_not() {
    let stand_ins = StandIns::new("other-work");
    let logs = stand_ins.root.join("logs");
    let report_beside = |other_work: &str| {
        fs::create_dir_all(logs.join("saving")).unwrap();
        fs::write(
            logs.join("saving/saving.log"),
            "save: ms=0.600 blocks=3\n".repeat(20),
        )
        .unwrap();
        fs::write(logs.join("saving/other-work.log"), other_work).unwrap();
        printed(&stand_ins.measured(&["saving", "--logs", &logs.display().to_string()]))
    };

    let disturbed = report_beside(
        "other work: processors=0.4\nother work: processors=7.4\nother work: processors=2.0\n\
         other work: processors=1.9\n",
    );
    let left_alone = report_beside("other work: processors=0.4\nother work: processors=1.9\n");

    assert!(
        disturbed.ends_with(
            "\n\nOther work on the machine took up to 7.4 processors, and 2 or more in 2 of the 4 seconds this was \
             measured, so a slow time here may be its doing: measure again.\n"
        ),
        "{disturbed}"
    );
    assert!(!left_alone.contains("Other work"), "{left_alone}");
    stand_ins.remove();
}

#[test]
fn the_eleventh_run_removes_the_oldest_and_no_folder_of_another_name() {
    let stand_ins = StandIns::new("ten-kept");
    stand_ins.earlier_run("notes");
    for hour in 10..20 {
        stand_ins.earlier_run(&format!("20260101-{hour}0000-7"));
    }

    stand_ins.measured(&["saving"]);

    let names: Vec<String> = stand_ins
        .runs()
        .iter()
        .map(|run| run.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 11);
    assert_eq!(names[0], "20260101-110000-7");
    assert_eq!(names[10], "notes");
    stand_ins.remove();
}
