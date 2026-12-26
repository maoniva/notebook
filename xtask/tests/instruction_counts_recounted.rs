use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git_environment::in_folder_repository;

const COUNTS_FOLDER: &str = "crates/notebook-test-support/instruction-counts";

const CALLGRIND: &str = r#"
for word in "$@"; do
    case $word in
    --callgrind-out-file=*) out=${word#*=} ;;
    esac
    script=$word
done
interaction=$(basename "$script" .script)
run=1
while ! (set -C; : > "$root/run-$run-of-$interaction") 2>/dev/null; do run=$((run + 1)); done
count=$(sed -n "${run}p" "$root/$interaction.counts")
printf 'desc: Trigger: --dump-after=counted_work\ntotals: %s\n' "$count" > "$out.1"
"#;

struct Counted {
    root: PathBuf,
}

impl Counted {
    fn new(name: &str, counts: &[u64]) -> Self {
        let counted = Self {
            root: crate::scratch::test_folder(&format!("instruction-counts-{name}")),
        };
        counted.remove();
        counted.program("cargo", ":");
        counted.program("valgrind", CALLGRIND);
        counted.file(&format!("{COUNTS_FOLDER}/saving.script"), "");
        counted.file(
            &format!("{COUNTS_FOLDER}/baseline.txt"),
            "saving | 1000000 | the first count\n",
        );
        let lines: Vec<String> = counts.iter().map(u64::to_string).collect();
        counted.file("saving.counts", &(lines.join("\n") + "\n"));
        counted
    }

    fn file(&self, path: &str, text: &str) {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn program(&self, name: &str, shell: &str) {
        let path = format!("bin/{name}");
        self.file(
            &path,
            &format!("#!/bin/sh\nset -e\nroot={}\n{shell}\n", self.root.display()),
        );
        fs::set_permissions(self.root.join(path), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn judged(&self, arguments: &[&str]) -> (bool, String) {
        let path = format!(
            "{}:{}",
            self.root.join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let output = in_folder_repository(&mut Command::new(env!("CARGO_BIN_EXE_xtask")))
            .arg("instruction-counts")
            .args(arguments)
            .current_dir(&self.root)
            .env("PATH", path)
            .output()
            .unwrap();
        let printed =
            String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap();
        (output.status.success(), printed)
    }

    fn remove(&self) {
        let dumps =
            Path::new("/var/tmp/notebook-rust/worktrees").join(self.root.file_name().unwrap());
        for folder in [&self.root, &dumps] {
            if folder.exists() {
                fs::remove_dir_all(folder).unwrap();
            }
        }
    }
}

#[test]
fn a_count_that_jumps_past_the_allowance_once_is_counted_twice_more_and_passes_on_the_middle_one() {
    let counted = Counted::new("jumped-once", &[1_012_800, 1_000_100, 999_900]);

    let (passed, printed) = counted.judged(&["--save", "saved.txt"]);

    assert_eq!(
        printed,
        "saving moved to 1012800 instructions, +1.28% from 1000000, so it was counted twice more: 999900 and 1000100; \
         the middle one stands\n\
         saving: 1000100 instructions, +0.01% on its baseline of 1000000\n"
    );
    assert!(passed);
    assert_eq!(
        fs::read_to_string(counted.root.join("saved.txt")).unwrap(),
        "saving 1000100\n"
    );
    counted.remove();
}

#[test]
fn a_count_that_grew_past_the_allowance_in_each_run_fails() {
    let counted = Counted::new("grew", &[1_020_000, 1_020_200, 1_020_100]);

    let (passed, printed) = counted.judged(&[]);

    assert!(
        printed.contains("saving grew to 1020100 instructions, 2.01% over its baseline of 1000000"),
        "{printed}"
    );
    assert!(!passed);
    counted.remove();
}

#[test]
fn a_count_that_drops_once_does_not_become_the_count_saved_for_the_changes_built_on_it() {
    let counted = Counted::new("dropped-once", &[988_000, 1_000_000, 1_000_100]);

    let (passed, _) = counted.judged(&["--save", "saved.txt"]);

    assert!(passed);
    assert_eq!(
        fs::read_to_string(counted.root.join("saved.txt")).unwrap(),
        "saving 1000000\n"
    );
    counted.remove();
}

#[test]
fn a_count_held_to_its_bases_is_counted_again_past_what_a_change_may_add() {
    let counted = Counted::new("jumped-from-its-base", &[1_006_000, 1_000_000, 1_000_100]);
    counted.file("base.txt", "saving 1000000\n");

    let (passed, printed) = counted.judged(&["--against", "base.txt"]);

    assert_eq!(
        printed,
        "saving moved to 1006000 instructions, +0.60% from 1000000, so it was counted twice more: 1000000 and 1000100; \
         the middle one stands\n\
         saving: 1000100 instructions, +0.01% on its base's 1000000, +0.01% on its baseline of 1000000\n"
    );
    assert!(passed);
    counted.remove();
}

#[test]
fn a_count_within_the_allowance_is_counted_once() {
    let counted = Counted::new("counted-once", &[1_009_000]);

    let (passed, printed) = counted.judged(&[]);

    assert_eq!(
        printed,
        "saving: 1009000 instructions, +0.90% on its baseline of 1000000\n"
    );
    assert!(passed);
    counted.remove();
}

#[test]
fn a_count_of_several_runs_is_not_counted_again() {
    let counted = Counted::new("several-runs", &[1_020_000, 1_020_100, 1_020_200]);

    let (passed, printed) = counted.judged(&["--runs", "3"]);

    assert!(
        printed.starts_with(
            "saving: 3 runs from 1020000 to 1020200 instructions, a spread of 0.02%\n\
             saving: 1020100 instructions, +2.01% on its baseline of 1000000\n"
        ),
        "{printed}"
    );
    assert!(!passed);
    counted.remove();
}

#[test]
fn each_of_several_moved_counts_is_judged_on_its_own_runs() {
    let counted = Counted::new("several-moved", &[1_020_000, 1_000_000, 1_000_000]);
    counted.file(
        &format!("{COUNTS_FOLDER}/baseline.txt"),
        "launch | 5000000 | the first count\nsaving | 1000000 | the first count\ntyping | 300000 | the first count\n",
    );
    counted.file(&format!("{COUNTS_FOLDER}/launch.script"), "");
    counted.file(&format!("{COUNTS_FOLDER}/typing.script"), "");
    counted.file("launch.counts", "5000000\n");
    counted.file("typing.counts", "320000\n300000\n300000\n");

    let (passed, printed) = counted.judged(&["--save", "saved.txt"]);

    assert!(passed, "{printed}");
    assert_eq!(
        fs::read_to_string(counted.root.join("saved.txt")).unwrap(),
        "launch 5000000\nsaving 1000000\ntyping 300000\n"
    );
    counted.remove();
}

#[test]
fn a_count_that_drops_from_its_bases_by_more_than_a_change_may_add_is_counted_again() {
    let counted = Counted::new("dropped-from-its-base", &[993_000, 1_000_000, 1_000_000]);
    counted.file("base.txt", "saving 1000000\n");

    let (passed, _) = counted.judged(&["--against", "base.txt", "--save", "saved.txt"]);

    assert!(passed);
    assert_eq!(
        fs::read_to_string(counted.root.join("saved.txt")).unwrap(),
        "saving 1000000\n"
    );
    counted.remove();
}
