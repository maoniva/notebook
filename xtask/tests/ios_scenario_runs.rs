use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use crate::git_environment::in_folder_repository;

const SCENARIO_FILES: [(&str, &str); 6] = [
    (
        "scenario.sh",
        "echo \"$1\" >>\"$MAC/steps.txt\"\n\
         [ \"$1\" != install ] || [ ! -e \"$MAC/install-hangs\" ] || sleep 60\n",
    ),
    ("s1-passes.sh", "echo ALL AS EXPECTED\n"),
    ("s2-fails.sh", "echo NOT AS EXPECTED\n"),
    ("s3-pictures.sh", "echo look at the pictures\n"),
    (
        "s4-hangs.sh",
        "sleep 60 &\necho $! >\"$MAC/hanging.pid\"\necho before the hang\nwait\n",
    ),
    (
        "s5-waits-for-a-renewal.sh",
        "until [ -e \"$MAC/renewed\" ]; do sleep 0.05; done\necho ALL SAME\n",
    ),
];

const STAND_IN_PROGRAMS: [(&str, &str); 3] = [
    (
        "ssh",
        "[ ! -e \"$MAC/away\" ] || exit 255\n\
         while [ \"$1\" != stand-in-mac ]; do shift; done\nshift\nexec sh -c \"$*\"\n",
    ),
    (
        "pmset",
        "if [ -e \"$MAC/on-battery\" ]; then echo \"Now drawing from 'Battery Power'\"\n\
         else echo \"Now drawing from 'AC Power'\"; fi\n",
    ),
    (
        "livetree",
        "case \"$1 $2\" in\n\
         'simulator keepalive') touch \"$MAC/renewed\" ;;\n\
         'simulator run')\n\
         echo lease >>\"$MAC/steps.txt\"\n\
         [ ! -e \"$MAC/no-lease\" ] || exit 143\n\
         while [ \"$1\" != -- ]; do shift; done\nshift\nexec \"$@\" ;;\n\
         'task --medium') [ ! -e \"$MAC/no-build\" ] || exit 1 ;;\n\
         esac\n",
    ),
];

struct StandInMac {
    folder: PathBuf,
    name: String,
}

impl StandInMac {
    fn new(behaviour: &str) -> Self {
        let name = format!("{behaviour}-{}", std::process::id());
        let folder = PathBuf::from(format!(
            "/var/tmp/notebook-rust/tests/xtask/ios-scenarios-{name}"
        ));
        let _gone = fs::remove_dir_all(&folder);
        let mac = Self { folder, name };
        let tools = mac.repository().join("tools");
        for copied in ["run-ios-scenarios.py", "protected_data_folders.py"] {
            let source = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tools")
                .join(copied);
            write(
                &tools.join(copied),
                &fs::read_to_string(source).expect("a tool"),
            );
        }
        write(
            &tools.join("protected-data-folders.txt"),
            "stand-in-notes\n",
        );
        write(&mac.repository().join(".gitignore"), "__pycache__/\n");
        write(&tools.join("mac-env.sh"), "true\n");
        write_program(&tools.join("bundle-ios.sh"), "true\n");
        write_program(
            &tools.join("sync-mac.sh"),
            "[ ! -e \"$MAC/drops-at-checkout\" ] || { touch \"$MAC/away\"; echo No space left; exit 255; }\n\
             [ ! -e \"$MAC/slow-checkout\" ] || { touch \"$MAC/checking-out\"; sleep 2; }\n\
             rm -rf \"$1\" && git clone --quiet . \"$1\" 2>/dev/null\n",
        );
        for (file, text) in SCENARIO_FILES {
            write(&tools.join("ios-scenarios").join(file), text);
        }
        for (program, text) in STAND_IN_PROGRAMS {
            write_program(&mac.folder.join("programs").join(program), text);
        }
        write(&mac.folder.join("library.sqlite"), "a library");
        for arguments in [
            &["init", "--quiet"][..],
            &["add", "--all"],
            &["commit", "--quiet", "--message", "Fixture"],
        ] {
            let status = in_folder_repository(&mut Command::new("git"))
                .args([
                    "-c",
                    "user.name=Fixture",
                    "-c",
                    "user.email=fixture@localhost",
                ])
                .args(arguments)
                .current_dir(mac.repository())
                .status()
                .expect("git runs");
            assert!(status.success());
        }
        mac
    }

    fn repository(&self) -> PathBuf {
        self.folder.join("repository")
    }

    fn marked(self, mark: &str) -> Self {
        write(&self.folder.join(mark), "");
        self
    }

    fn unmark(&self, mark: &str) {
        fs::remove_file(self.folder.join(mark)).expect("a mark");
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new("python3");
        in_folder_repository(&mut command)
            .arg("-I")
            .arg(self.repository().join("tools/run-ios-scenarios.py"))
            .args(arguments)
            .args(["--name", &self.name])
            .env("MAC", &self.folder)
            .env("NOTEBOOK_MAC_HOST", "stand-in-mac")
            .env("NOTEBOOK_SCENARIO_LEASE_RENEWAL_SECONDS", "0.1")
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.folder.join("programs").display(),
                    std::env::var("PATH").expect("a PATH")
                ),
            );
        command
    }

    fn tool(&self, arguments: &[&str]) -> Output {
        self.command(arguments).output().expect("the tool runs")
    }

    fn run(&self, options: &[&str], scenarios: &[&str]) -> Output {
        let library = self.folder.join("library.sqlite").display().to_string();
        let run = [
            &["run", "--library", &library, "--wait", "0.5"],
            options,
            scenarios,
        ]
        .concat();
        self.tool(&run)
    }

    fn results(&self) -> PathBuf {
        Path::new("/var/tmp/notebook-rust/ios-scenarios").join(&self.name)
    }

    fn on_the_mac(&self, kind: &str) -> PathBuf {
        PathBuf::from(format!(
            "/var/tmp/notebook-rust/ios-scenarios-{kind}-{}",
            self.name
        ))
    }

    fn steps(&self) -> String {
        fs::read_to_string(self.folder.join("steps.txt")).unwrap_or_default()
    }
}

impl Drop for StandInMac {
    fn drop(&mut self) {
        let _stopped = self.command(&["stop"]).output();
        for folder in [
            self.folder.clone(),
            self.results(),
            self.on_the_mac("run"),
            self.on_the_mac("checkout"),
        ] {
            let _gone = fs::remove_dir_all(folder);
        }
        let _gone = fs::remove_file(
            self.results()
                .with_file_name(format!(".{}.lock", self.name)),
        );
        let _gone = fs::remove_file(
            self.results()
                .with_file_name(format!(".{}.json", self.name)),
        );
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    fs::write(path, text).expect("a file");
}

fn write_program(path: &Path, text: &str) {
    write(path, &format!("#!/bin/sh\n{text}"));
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("a program");
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_ended(output: &Output, code: i32, saying: &[&str]) {
    let said = said(output);
    assert_eq!(output.status.code(), Some(code), "{said}");
    for expected in saying {
        assert!(
            said.contains(expected),
            "{expected:?} is not said in:\n{said}"
        );
    }
}

#[test]
fn each_scenario_runs_in_a_lease_of_its_own_and_its_output_comes_back() {
    let mac = StandInMac::new("each-in-a-lease");

    let output = mac.run(&[], &["s1-passes", "s3-pictures"]);

    assert_ended(
        &output,
        0,
        &[
            "passed: s1-passes: ALL AS EXPECTED (",
            "LOOK AT IT: s3-pictures: look at the pictures (",
        ],
    );
    assert_eq!(
        mac.steps(),
        "lease\ninstall\nuninstall\nlease\ninstall\nuninstall\n"
    );
    assert_eq!(
        fs::read_to_string(mac.results().join("s3-pictures/output.txt")).expect("the output"),
        "look at the pictures\n"
    );
}

#[test]
fn a_failed_scenario_fails_the_run_and_the_next_one_still_runs() {
    let mac = StandInMac::new("failed-scenario");

    let output = mac.run(&[], &["s2-fails", "s1-passes"]);

    assert_ended(
        &output,
        1,
        &["FAILED: s2-fails: NOT AS EXPECTED (", "passed: s1-passes"],
    );
}

#[test]
fn a_mac_that_is_away_or_on_battery_starts_nothing_and_asks_to_run_again() {
    for (mark, trouble) in [("away", "does not answer"), ("on-battery", "is on battery")] {
        let mac = StandInMac::new(mark).marked(mark);

        let output = mac.run(&["--wait", "0.005"], &["s1-passes"]);

        assert_ended(
            &output,
            75,
            &[
                &format!("The Mac {trouble}; waiting for it\n"),
                &format!("The Mac still {trouble} and nothing was started: run this again\n"),
            ],
        );
        assert_eq!(mac.steps(), "");
    }
}

#[test]
fn a_run_outlives_the_connection_and_wait_brings_its_results_back() {
    let mac = StandInMac::new("outlives-the-connection");
    let started = mac.run(&["--wait", "0.02"], &["s5-waits-for-a-renewal"]);
    let mac = mac.marked("away");

    let while_away = mac.tool(&["wait", "--wait", "0.005"]);
    mac.unmark("away");
    let after = mac.tool(&["wait", "--wait", "0.5"]);

    assert!(
        matches!(started.status.code(), Some(0 | 75)),
        "{}",
        said(&started)
    );
    assert_ended(
        &while_away,
        75,
        &["The Mac does not answer; the job goes on"],
    );
    assert_ended(&after, 0, &["passed: s5-waits-for-a-renewal", "ALL SAME"]);
}

#[test]
fn a_scenario_past_its_minutes_is_stopped_with_all_it_started_and_the_next_one_runs() {
    let mac = StandInMac::new("past-its-minutes");

    let output = mac.run(&["--minutes", "0.01"], &["s4-hangs", "s1-passes"]);

    assert_ended(
        &output,
        1,
        &[
            "stopped after 0.01 minutes, at: before the hang (",
            "passed: s1-passes",
        ],
    );
    assert!(!runs(&mac.folder.join("hanging.pid")));
}

#[test]
fn an_install_that_hangs_is_stopped_at_the_minutes_given_too() {
    let mac = StandInMac::new("install-hangs").marked("install-hangs");

    let output = mac.run(&["--minutes", "0.005"], &["s1-passes"]);

    assert_ended(
        &output,
        1,
        &["FAILED: s1-passes: stopped after 0.005 minutes, at: no output"],
    );
    assert_eq!(mac.steps(), "lease\ninstall\nuninstall\n");
}

#[test]
fn a_run_cut_off_before_it_started_never_reports_the_one_before_it() {
    let mac = StandInMac::new("cut-off");
    let before = mac.run(&[], &["s1-passes"]);
    let mac = mac.marked("drops-at-checkout");

    let cut_off = mac.run(&[], &["s2-fails"]);
    mac.unmark("away");
    let after = mac.tool(&["wait"]);

    assert_ended(&before, 0, &["passed: s1-passes"]);
    assert_ended(
        &cut_off,
        75,
        &[
            "The Mac does not answer: run this again. The connection dropped",
            "No space left",
        ],
    );
    assert_ended(
        &after,
        75,
        &["The Mac has not started this run: use `run` again"],
    );
    assert!(!mac.results().exists());
}

#[test]
fn the_mac_gets_the_work_tree_with_what_is_not_committed_and_without_what_is_deleted() {
    let mac = StandInMac::new("work-tree");
    let scenarios = mac.repository().join("tools/ios-scenarios");
    fs::remove_file(scenarios.join("s2-fails.sh")).expect("a scenario");
    write(&scenarios.join("s1-passes.sh"), "ls \"${0%/*}\" | xargs\n");
    write(&scenarios.join("s6-new.sh"), "echo ALL SAME\n");

    let output = mac.run(&[], &["s1-passes", "s6-new"]);

    assert_ended(
        &output,
        0,
        &[
            "with 2 files changed and 1 deleted, not committed\n",
            "LOOK AT IT: s1-passes: s1-passes.sh s3-pictures.sh s4-hangs.sh s5-waits-for-a-renewal.sh s6-new.sh \
             scenario.sh (",
            "passed: s6-new: ALL SAME (",
        ],
    );
}

#[test]
fn a_second_run_of_a_name_is_refused_while_the_first_checks_out() {
    let mac = StandInMac::new("both-start").marked("slow-checkout");
    let library = mac.folder.join("library.sqlite").display().to_string();
    let first = mac
        .command(&["run", "--library", &library, "s1-passes"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("the tool starts");
    until_there(&mac.folder.join("checking-out"));

    let second = mac.run(&[], &["s2-fails"]);

    assert_ended(&second, 1, &["is starting: give this one another --name"]);
    let first = first.wait_with_output().expect("the first run");
    assert_ended(&first, 0, &["passed: s1-passes"]);
}

#[test]
fn the_simulator_a_run_drives_cannot_be_given() {
    let mac = StandInMac::new("own-simulator");

    let output = mac.run(&["--set", "SCENARIO_UDID=another"], &["s1-passes"]);

    assert_ended(&output, 1, &["SCENARIO_UDID is the run's own to give"]);
}

#[test]
fn a_lease_that_ends_before_its_scenario_fails_it() {
    let mac = StandInMac::new("lease-ends").marked("no-lease");

    let output = mac.run(&[], &["s1-passes"]);

    assert_ended(
        &output,
        1,
        &["the simulator's lease ended with 143 before the scenario did: see job.txt"],
    );
}

#[test]
fn an_app_that_does_not_build_runs_no_scenario_and_fails() {
    let mac = StandInMac::new("no-build").marked("no-build");

    let output = mac.run(&[], &["s1-passes"]);

    assert_ended(&output, 1, &["The app was not built: see job.txt\n"]);
    assert_eq!(mac.steps(), "");
}

#[test]
fn a_second_run_of_a_name_is_refused_until_the_first_is_stopped_with_its_scenario() {
    let mac = StandInMac::new("second-run");
    let first = mac.run(&["--wait", "0.01"], &["s4-hangs"]);
    until_there(&mac.folder.join("hanging.pid"));

    let second = mac.run(&[], &["s1-passes"]);
    let cleaned_early = mac.tool(&["clean"]);
    let stopped = mac.tool(&["stop"]);
    let hangs_on = runs(&mac.folder.join("hanging.pid"));
    let cleaned = mac.tool(&["clean"]);

    assert_ended(&first, 75, &["Not over yet: go on with"]);
    assert_ended(&second, 1, &["is not over: wait for it, stop it"]);
    assert_ended(&cleaned_early, 1, &["is not over: stop it first"]);
    assert_ended(&stopped, 0, &["Stopped second-run"]);
    assert!(!hangs_on);
    assert_ended(&cleaned, 0, &["Removed the checkout"]);
    assert!(!mac.on_the_mac("checkout").exists() && !mac.on_the_mac("run").exists());
}

#[test]
fn a_script_of_ones_own_gets_the_scenarios_folder_and_the_variables_set() {
    let mac = StandInMac::new("own-script");
    let own = mac.folder.join("look.sh");
    write(
        &own,
        "[ -e \"$SCENARIO_SCRIPTS/scenario.sh\" ] && cp \"$SCENARIO_LIBRARY\" \"$SCENARIO_RESULTS/copy\" && \
         echo \"$SCENARIO_LANGUAGES\"\n",
    );

    let output = mac.run(
        &["--set", "SCENARIO_LANGUAGES=en-US de-DE"],
        &[&own.display().to_string()],
    );

    assert_ended(&output, 0, &["LOOK AT IT: look: en-US de-DE ("]);
    assert_eq!(
        fs::read_to_string(mac.results().join("look/copy")).expect("the copy"),
        "a library"
    );
}

#[test]
fn a_library_in_a_protected_data_folder_and_an_unknown_scenario_are_refused() {
    let mac = StandInMac::new("refused");

    let protected = mac.tool(&[
        "run",
        "--library",
        "/var/tmp/stand-in-notes/library.sqlite",
        "s1-passes",
    ]);
    let unknown = mac.run(&[], &["s9-unknown"]);

    assert_ended(&protected, 1, &["a protected data folder"]);
    assert_ended(&unknown, 1, &["No scenario is named s9-unknown"]);
    assert_eq!(mac.steps(), "");
}

fn until_there(path: &Path) {
    let began = Instant::now();
    while !path.exists() {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "{} never came",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn runs(pid_file: &Path) -> bool {
    let pid = fs::read_to_string(pid_file).expect("a process id");
    let shown = Command::new("ps")
        .args(["-o", "stat=", "-p", pid.trim()])
        .output()
        .expect("ps runs");
    let state = String::from_utf8_lossy(&shown.stdout).trim().to_owned();
    let killed_and_not_yet_reaped = state.starts_with('Z');
    !state.is_empty() && !killed_and_not_yet_reaped
}
