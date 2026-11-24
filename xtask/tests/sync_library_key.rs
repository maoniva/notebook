use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    succeeded: bool,
    output: String,
    errors: String,
}

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/sync-library-key.py")
}

fn copy_keys(from: &Path, to: &Path) -> Run {
    let output = Command::new("python3")
        .arg(tool())
        .arg(from)
        .arg(to)
        .output()
        .expect("python3 runs the tool");
    Run {
        succeeded: output.status.success(),
        output: String::from_utf8_lossy(&output.stdout).into_owned(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn scratch(name: &str) -> PathBuf {
    let folder = PathBuf::from(format!(
        "/var/tmp/notebook-rust/tests/xtask/sync-library-key-{name}-{}",
        std::process::id()
    ));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn data_folder_with_a_key(folder: &Path, key: &[u8]) -> PathBuf {
    let data_folder = folder.join("from");
    fs::create_dir_all(data_folder.join("library-keys")).expect("a store folder");
    fs::write(data_folder.join("library-keys/AAECAwQFBgcICQoLDA0ODw"), key).expect("a key");
    data_folder
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("the path").permissions().mode() & 0o777
}

#[test]
fn a_key_is_copied_into_a_folder_and_a_file_the_user_alone_reads_and_never_over_another() {
    let folder = scratch("copied");
    let from = data_folder_with_a_key(&folder, b"the key");
    let to = folder.join("to");

    let first = copy_keys(&from, &to);
    let again = copy_keys(&from, &to);
    fs::write(
        from.join("library-keys/AAECAwQFBgcICQoLDA0ODw"),
        b"another key",
    )
    .expect("a key");
    let other = copy_keys(&from, &to);

    assert_eq!(
        (first.succeeded, first.output.as_str()),
        (true, "sync-library-key: copied AAECAwQFBgcICQoLDA0ODw\n")
    );
    assert_eq!(mode(&to.join("library-keys")), 0o700);
    assert_eq!(mode(&to.join("library-keys/AAECAwQFBgcICQoLDA0ODw")), 0o600);
    assert_eq!(
        (again.succeeded, again.output.as_str()),
        (
            true,
            "sync-library-key: AAECAwQFBgcICQoLDA0ODw is there already\n"
        )
    );
    assert!(!other.succeeded);
    assert_eq!(
        fs::read(to.join("library-keys/AAECAwQFBgcICQoLDA0ODw")).expect("the key"),
        b"the key"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_data_folder_of_another_app_or_outside_var_tmp_is_refused() {
    let folder = scratch("refused");
    let from = data_folder_with_a_key(&folder, b"the key");
    for other_app in [
        "com.avinoam.notebook",
        "com.avinoam.notebook2",
        "com.avinoam.notebook-rust",
    ] {
        let to = folder.join(other_app).join("data");
        let refused = copy_keys(&from, &to);
        assert!(!refused.succeeded, "{other_app}");
        assert_eq!(
            refused.errors,
            format!(
                "sync-library-key: refused: {} is in {other_app}, which holds the owner's real notes\n",
                to.display()
            )
        );
        assert!(!to.exists(), "{other_app}");
    }
    let outside = copy_keys(&from, Path::new("/tmp/sync-library-key-outside"));
    assert_eq!(
        (outside.succeeded, outside.errors.as_str()),
        (
            false,
            "sync-library-key: refused: /tmp/sync-library-key-outside is not under /var/tmp\n"
        )
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}
