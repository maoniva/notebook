use crate::fixture::{ALLOW_HINT, small_workspace};

const NOT_CHECKED: &str = "  not checked: a cargo command inside a quoted string, such as one given to sh -c or ssh, \
                           and tools that are not shell scripts\n";
const FIX: &str = "outside livetree's queue; give it to `livetree task ... --`, run the script only from a task of \
                   .ltconf, or have the script refuse to run outside a livetree job with \
                   `[ -n \"${LIVETREE_JOB_TOKEN:-}\" ] || ...`";
const GUARDED_SCRIPT: &str = "#!/bin/sh\n[ -n \"${LIVETREE_JOB_TOKEN:-}\" ] || { echo \"run it through livetree\" >&2; \
                              exit 1; }\ncargo build --locked\n";
const TASKS: &str = "name: fixture\n\ninit:\n  script: tools/warm.sh\n\ntasks:\n  build: cargo build --locked\n  \
                     drive: tools/drive.sh\n  verify:\n    cmd: tools/verify.sh\n    testThreads: share\n";

fn failure(path: &str, line: usize, cargo_command: &str) -> String {
    format!("queued-builds | {path} | rule 13: {path}:{line} runs cargo {cargo_command} {FIX}\n")
}

#[test]
fn a_heavy_cargo_command_outside_the_queue_fails_naming_the_file_and_line() {
    let outcome = small_workspace("queued_builds_outside")
        .file(".ltconf", TASKS)
        .file(
            "tools/by-hand.sh",
            "#!/bin/sh\nset -eu\ncd \"$(dirname \"$0\")/..\"\ncargo build --locked -p notebook-desktop\n\
             result=$(cargo xtask touches-sync)\n",
        )
        .file(
            ".githooks/pre-push",
            "#!/bin/sh\nwhile read -r line; do\n    printf '%s\\n' \"$line\" | cargo +stable xtask touches-sync\ndone\n",
        )
        .file("tools/warm.sh", "#!/bin/sh\ncargo nextest run\n")
        .check(&["queued-builds"]);

    assert_eq!(
        outcome.output,
        failure(".githooks/pre-push", 3, "xtask")
            + &failure("tools/by-hand.sh", 4, "build")
            + &failure("tools/by-hand.sh", 5, "xtask")
            + &failure("tools/warm.sh", 2, "nextest")
            + "queued-builds: 4 failures\n"
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn cargo_in_comments_text_here_documents_and_light_commands_passes() {
    let outcome = small_workspace("queued_builds_mentions")
        .file(
            "tools/setup.sh",
            "#!/usr/bin/env bash\n# Run cargo build after this.\necho \"then run cargo build --locked\"\n\
             usage='usage: cargo test'\ncat > notes <<'NOTES'\ncargo build\nNOTES\ncargo fmt --all\n\
             installed=$(cargo nextest --version 2>/dev/null)\nls target # cargo build\n",
        )
        .file("tools/notes.py", "import subprocess\nsubprocess.run(['cargo', 'build'])\n")
        .check(&["queued-builds"]);

    assert_eq!(
        outcome.output,
        "queued-builds: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn cargo_given_to_livetree_or_in_a_queued_script_passes() {
    let outcome = small_workspace("queued_builds_queued")
        .file(".ltconf", TASKS)
        .file(
            "tools/sync-check.sh",
            "#!/bin/sh\nlivetree task --heavy -- cargo build --locked\nIPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task \
             --medium -- \\\n    cargo build --release\nlivetree task --heavy -- tools/apple.sh ios\n",
        )
        .file("tools/verify.sh", "#!/bin/sh\nrun_step clippy cargo clippy --workspace\n")
        .file(
            "tools/drive.sh",
            "#!/bin/sh\nhere=$(dirname \"$0\")\ncase \"$(uname -s)\" in\n    Darwin) exec \"$here/drive-mac.sh\" \"$@\" ;;\n\
             \x20   *) exec \"$here/drive-linux.sh\" \"$@\" ;;\nesac\n",
        )
        .file("tools/drive-linux.sh", "#!/bin/sh\ncargo build -p notebook-script-driver\n")
        .file("tools/drive-mac.sh", "#!/bin/sh\ncargo build -j 2 -p notebook-script-driver\n")
        .file("tools/apple.sh", "#!/bin/sh\ncargo build --target aarch64-apple-ios\n")
        .file(
            "tools/guarded.sh",
            GUARDED_SCRIPT,
        )
        .check(&["queued-builds"]);

    assert_eq!(
        outcome.output,
        "queued-builds: ok\n".to_owned() + NOT_CHECKED
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_script_that_an_unqueued_script_also_runs_fails() {
    let outcome = small_workspace("queued_builds_also_by_hand")
        .file(".ltconf", TASKS)
        .file(
            "tools/drive.sh",
            "#!/bin/sh\nexec tools/drive-linux.sh \"$@\"\n",
        )
        .file(
            "tools/by-hand.sh",
            "#!/bin/sh\ntools/drive-linux.sh smoke\n",
        )
        .file(
            "tools/drive-linux.sh",
            "#!/bin/sh\ncargo build -p notebook-script-driver\n",
        )
        .check(&["queued-builds"]);

    assert_eq!(
        outcome.output,
        failure("tools/drive-linux.sh", 2, "build")
            + "queued-builds: 1 failure\n"
            + NOT_CHECKED
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}
