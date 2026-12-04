use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    succeeded: bool,
    output: String,
    errors: String,
}

fn tools_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools")
}

fn run(command: &mut Command) -> Run {
    let output = command.output().expect("the guard runs");
    Run {
        succeeded: output.status.success(),
        output: String::from_utf8_lossy(&output.stdout).into_owned(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn shell_guard(call: &str, path: &Path) -> Run {
    run(Command::new("sh")
        .arg("-c")
        .arg(format!(
            "set -eu; tools_folder=$1; . \"$tools_folder/protected-data-folders.sh\"; {call} \"$2\"; \
             echo \"passed ${{XDG_DATA_HOME:-}}\""
        ))
        .arg("sh")
        .arg(tools_folder())
        .arg(path)
        .env_remove("XDG_DATA_HOME"))
}

fn python_guard(path: &Path) -> Run {
    run(Command::new("python3")
        .arg("-I")
        .arg("-c")
        .arg(
            "import sys; sys.path.insert(0, sys.argv[1]); import protected_data_folders as guard\n\
             try:\n    print(guard.refuse_protected_data_folder(sys.argv[2]))\n\
             except guard.InProtectedDataFolder as refused:\n    sys.exit(str(refused))",
        )
        .arg(tools_folder())
        .arg(path))
}

fn scratch(name: &str) -> PathBuf {
    let folder = PathBuf::from(format!(
        "/var/tmp/notebook-rust/tests/xtask/protected-data-folders-{name}-{}",
        std::process::id()
    ));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn refusal(path: &Path, folder: &str) -> String {
    format!(
        "Refused: {} lies in {folder}, a protected data folder (tools/protected-data-folders.txt)\n",
        path.display()
    )
}

#[test]
fn the_shell_guard_refuses_a_path_through_any_protected_data_folder_by_its_text_and_passes_others()
{
    let folder = scratch("by-text");
    for stand_in in [
        "com.maoniva.notebook",
        "com.avinoam.notebook",
        "com.avinoam.notebook2",
        "com.avinoam.notebook-rust",
    ] {
        let path = folder.join("share").join(stand_in).join("library.sqlite");

        let refused = shell_guard("refuse_protected_data_folder", &path);

        assert_eq!(
            (refused.succeeded, refused.errors),
            (false, refusal(&path, stand_in)),
            "{stand_in}"
        );
    }
    let passed = shell_guard(
        "refuse_protected_data_folder",
        &folder.join("library.sqlite"),
    );
    assert_eq!(
        (passed.succeeded, passed.output.as_str()),
        (true, "passed \n")
    );
    assert!(!folder.join("share").exists());
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn both_guards_refuse_a_path_that_reaches_a_protected_data_folder_through_a_link_or_a_dangling_link()
 {
    let folder = scratch("through-links");
    fs::create_dir_all(folder.join("share/com.avinoam.notebook")).expect("a stand-in folder");
    std::os::unix::fs::symlink("share/com.avinoam.notebook", folder.join("notes")).expect("a link");
    std::os::unix::fs::symlink(
        folder.join("share/com.maoniva.notebook"),
        folder.join("dangling"),
    )
    .expect("a link");
    let through_link = folder.join("notes/library.sqlite");
    let through_dangling_link = folder.join("dangling/library-keys");

    let shell_link = shell_guard("refuse_protected_data_folder", &through_link);
    let shell_dangling = shell_guard("refuse_protected_data_folder", &through_dangling_link);
    let python_link = python_guard(&through_link);
    let python_dangling = python_guard(&through_dangling_link);

    assert_eq!(
        (shell_link.succeeded, shell_link.errors),
        (false, refusal(&through_link, "com.avinoam.notebook"))
    );
    assert_eq!(
        (shell_dangling.succeeded, shell_dangling.errors),
        (
            false,
            refusal(&through_dangling_link, "com.maoniva.notebook")
        )
    );
    assert_eq!(
        (python_link.succeeded, python_link.errors),
        (
            false,
            refusal(&through_link, "com.avinoam.notebook").replacen("Refused: ", "", 1)
        )
    );
    assert_eq!(
        (python_dangling.succeeded, python_dangling.errors),
        (
            false,
            refusal(&through_dangling_link, "com.maoniva.notebook").replacen("Refused: ", "", 1)
        )
    );
    assert_eq!(
        fs::read_dir(folder.join("share/com.avinoam.notebook"))
            .expect("the stand-in folder")
            .count(),
        0
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_scratch_data_home_is_made_and_exported_under_var_tmp_and_refused_elsewhere() {
    let folder = scratch("data-home");
    let data_home = folder.join("data");

    let used = shell_guard("use_scratch_data_home", &data_home);
    let outside = shell_guard(
        "use_scratch_data_home",
        Path::new("/tmp/notebook-data-home"),
    );
    let protected = shell_guard(
        "use_scratch_data_home",
        &folder.join("com.maoniva.notebook"),
    );

    assert_eq!(
        (used.succeeded, used.output),
        (true, format!("passed {}\n", data_home.display()))
    );
    assert!(data_home.is_dir());
    assert_eq!(
        (outside.succeeded, outside.errors.as_str()),
        (
            false,
            "Refused: /tmp/notebook-data-home is not under /var/tmp, so it is no scratch data home\n"
        )
    );
    assert!(!Path::new("/tmp/notebook-data-home").exists());
    assert_eq!(
        (protected.succeeded, protected.errors),
        (
            false,
            refusal(&folder.join("com.maoniva.notebook"), "com.maoniva.notebook")
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn built_in_sync_server(flag: &str, repository_root: &Path, server_file: Option<&Path>) -> Run {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(
            "set -eu; repository_root=$1; . \"$2/built-in-sync-server.sh\"; use_built_in_sync_server $3; \
             echo \"built in: ${#NOTEBOOK_BUILT_IN_SYNC_SERVER} characters\"",
        )
        .arg("sh")
        .arg(repository_root)
        .arg(tools_folder())
        .arg(flag)
        .env_remove("NOTEBOOK_SYNC_SERVER_FILE");
    if let Some(server_file) = server_file {
        command.env("NOTEBOOK_SYNC_SERVER_FILE", server_file);
    }
    run(&mut command)
}

#[test]
fn the_sync_servers_address_is_read_only_for_a_build_given_the_flag_and_never_printed() {
    let folder = scratch("sync-server");
    fs::create_dir_all(folder.join("tools")).expect("a stand-in tools folder");
    for name in ["protected-data-folders.sh", "protected-data-folders.txt"] {
        fs::copy(tools_folder().join(name), folder.join("tools").join(name)).expect("a copy");
    }
    fs::create_dir_all(folder.join("config")).expect("a stand-in config folder");
    fs::write(
        folder.join("config/sync-server"),
        "https://stand-in.example\n",
    )
    .expect("a stand-in address");

    let without_flag = built_in_sync_server("", &folder, None);
    let with_flag = built_in_sync_server("--with-sync-server", &folder, None);
    let protected_file = folder.join("com.avinoam.notebook/sync-server");
    let in_protected_folder =
        built_in_sync_server("--with-sync-server", &folder, Some(&protected_file));

    assert_eq!(
        (
            without_flag.succeeded,
            without_flag.output.as_str(),
            without_flag.errors.as_str()
        ),
        (
            false,
            "",
            "Refused: the sync server's address is read only for a build given --with-sync-server; a test names \
             its own address file in NOTEBOOK_SYNC_SERVER_FILE and passes the flag\n"
        )
    );
    assert_eq!(
        (with_flag.succeeded, with_flag.output),
        (
            true,
            format!(
                "Building with the sync server's address from {}/config/sync-server built in\n\
                 built in: 24 characters\n",
                folder.display()
            )
        )
    );
    assert_eq!(
        (in_protected_folder.succeeded, in_protected_folder.errors),
        (false, refusal(&protected_file, "com.avinoam.notebook"))
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn both_guards_refuse_a_folder_whose_name_holds_a_protected_start_anywhere_in_any_case() {
    let folder = scratch("anywhere");
    for (path, name) in [
        (
            folder.join("Group Containers/TEAM123.com.avinoam.standin/library.sqlite"),
            "TEAM123.com.avinoam.standin",
        ),
        (
            folder.join("backup-com.maoniva.notebook/library.sqlite"),
            "backup-com.maoniva.notebook",
        ),
        (
            folder.join("COM.MAONIVA.NOTEBOOK/library.sqlite"),
            "COM.MAONIVA.NOTEBOOK",
        ),
    ] {
        let shell = shell_guard("refuse_protected_data_folder", &path);
        let python = python_guard(&path);

        assert_eq!(
            (shell.succeeded, shell.errors),
            (false, refusal(&path, name)),
            "{name}"
        );
        assert_eq!(
            (python.succeeded, python.errors),
            (false, refusal(&path, name).replacen("Refused: ", "", 1)),
            "{name}"
        );
    }
    let other = folder.join("com-maoniva-notebook/library.sqlite");
    let shell_other = shell_guard("refuse_protected_data_folder", &other);
    let python_other = python_guard(&other);
    assert_eq!(
        (shell_other.succeeded, shell_other.output.as_str()),
        (true, "passed \n")
    );
    assert_eq!(
        (python_other.succeeded, python_other.output),
        (true, format!("{}\n", other.display()))
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn the_shell_guard_refuses_a_parent_folder_in_a_path_where_it_can_hide_a_link_and_the_python_guard_follows_it()
 {
    let folder = scratch("parent-folder");
    let stand_in = folder.join("com.maoniva.standin");
    fs::create_dir_all(&stand_in).expect("a stand-in folder");
    fs::create_dir_all(folder.join("scratch")).expect("a scratch folder");
    std::os::unix::fs::symlink(&stand_in, folder.join("scratch/link")).expect("a link");
    let hidden = folder.join("scratch/missing/../link/data");

    let used = shell_guard("use_scratch_data_home", &hidden);
    let refused = shell_guard("refuse_protected_data_folder", &hidden);
    let python = python_guard(&hidden);

    let parent_refusal = format!(
        "Refused: {} has .. in it, which can hide where it leads; name the folder without it\n",
        hidden.display()
    );
    assert_eq!(
        (used.succeeded, used.output.as_str(), used.errors.as_str()),
        (false, "", parent_refusal.as_str())
    );
    assert_eq!(
        (refused.succeeded, refused.errors.as_str()),
        (false, parent_refusal.as_str())
    );
    assert_eq!(
        (python.succeeded, python.errors),
        (
            false,
            refusal(&hidden, "com.maoniva.standin").replacen("Refused: ", "", 1)
        )
    );
    assert_eq!(fs::read_dir(&stand_in).expect("the stand-in").count(), 0);
    assert!(!folder.join("scratch/missing").exists());
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn sync_two_programs_refuses_an_output_folder_outside_var_tmp_before_it_removes_anything() {
    let folder = scratch("sync-two-programs");
    let outside = PathBuf::from(format!(
        "/tmp/notebook-rust-tests-sync-two-programs-{}",
        std::process::id()
    ));
    fs::create_dir_all(&outside).expect("a folder outside /var/tmp");
    fs::write(outside.join("kept"), "kept").expect("a file in it");
    fs::write(
        folder.join("livetree"),
        "#!/bin/sh\necho \"livetree ran\" >&2\nexit 1\n",
    )
    .expect("a stand-in livetree");
    fs::set_permissions(
        folder.join("livetree"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .expect("a runnable stand-in");
    let path = format!(
        "{}:{}",
        folder.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let refused = run(Command::new("sh")
        .arg(tools_folder().join("sync-two-programs-linux.sh"))
        .arg("http://127.0.0.1:9")
        .arg(&outside)
        .env("PATH", path));

    assert_eq!(
        (refused.succeeded, refused.errors),
        (
            false,
            format!(
                "Refused: {} is not under /var/tmp, so it is no scratch data home\n",
                outside.display()
            )
        )
    );
    assert_eq!(
        fs::read(outside.join("kept")).expect("the file stays"),
        b"kept"
    );
    fs::remove_dir_all(&outside).expect("the outside folder goes");
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
