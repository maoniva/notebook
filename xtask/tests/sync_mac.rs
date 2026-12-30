use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn crates_copied_only_in_part_are_never_marked_as_there() {
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/sync-mac.sh");
    let text = fs::read_to_string(tool).expect("the tool");
    let block_start = text.find("lock_hash=$(").expect("the hash of Cargo.lock");
    let (block, _) = text[block_start..]
        .split_once("\nfi\n")
        .expect("the end of the vendoring");
    let block = format!("{block}\nfi\n");
    let folder = PathBuf::from(format!(
        "/var/tmp/notebook-rust/tests/xtask/sync-mac-{}",
        std::process::id()
    ));
    let _gone = fs::remove_dir_all(&folder);
    let programs = folder.join("programs");
    fs::create_dir_all(&programs).expect("a folder");
    fs::write(folder.join("Cargo.lock"), "a lock file\n").expect("a lock file");
    for (program, script) in [
        ("ssh", "shift\nexec sh -c \"$*\"\n"),
        ("livetree", "mkdir -p crates-here\n"),
        ("rsync", "[ ! -e cut-off ] || exit 12\n"),
    ] {
        let path = programs.join(program);
        fs::write(&path, format!("#!/bin/sh\n{script}")).expect("a program");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("a program");
    }
    let vendored = |mark: bool| {
        if mark {
            fs::write(folder.join("cut-off"), "").expect("a mark");
        } else {
            let _gone = fs::remove_file(folder.join("cut-off"));
        }
        Command::new("sh")
            .arg("-c")
            .arg(format!(
                "set -eu\nmac_host=stand-in\nshared_folder=$PWD/shared\nmac_vendor_folder=$shared_folder/vendor\n\
                 linux_vendor_folder=$PWD/crates-here\n{block}"
            ))
            .current_dir(&folder)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    programs.display(),
                    std::env::var("PATH").expect("a PATH")
                ),
            )
            .output()
            .expect("sh runs")
            .status
            .success()
    };
    let marker = folder.join("shared/vendor/.cargo-lock-sha256");
    fs::create_dir_all(folder.join("shared/vendor")).expect("a folder");
    fs::write(&marker, "of another lock file\n").expect("a marker");

    let cut_off = vendored(true);
    let marked_after_the_cut_off = marker.exists();
    let whole = vendored(false);

    assert!(!cut_off && !marked_after_the_cut_off);
    assert!(whole && marker.exists());
    fs::remove_dir_all(&folder).expect("the folder is removed");
}
