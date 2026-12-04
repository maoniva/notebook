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
    let folder = crate::scratch::test_folder(&format!("sync-library-key-{name}"));
    let _gone = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn data_home_with_a_key(folder: &Path, key: &[u8]) -> PathBuf {
    let data_home = folder.join("from");
    fs::create_dir_all(data_home.join("app/library-keys")).expect("a store folder");
    fs::write(
        data_home.join("app/library-keys/AAECAwQFBgcICQoLDA0ODw"),
        key,
    )
    .expect("a key");
    data_home
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("the path").permissions().mode() & 0o777
}

#[test]
fn a_key_is_copied_into_a_folder_and_a_file_the_user_alone_reads_and_never_over_another() {
    let folder = scratch("copied");
    let from = data_home_with_a_key(&folder, b"the key");
    let to = folder.join("to");

    let first = copy_keys(&from, &to);
    let again = copy_keys(&from, &to);
    fs::write(
        from.join("app/library-keys/AAECAwQFBgcICQoLDA0ODw"),
        b"another key",
    )
    .expect("a key");
    let other = copy_keys(&from, &to);

    assert_eq!(
        (first.succeeded, first.output.as_str()),
        (true, "sync-library-key: copied AAECAwQFBgcICQoLDA0ODw\n")
    );
    assert_eq!(mode(&to.join("app/library-keys")), 0o700);
    assert_eq!(
        mode(&to.join("app/library-keys/AAECAwQFBgcICQoLDA0ODw")),
        0o600
    );
    assert_eq!(
        (again.succeeded, again.output.as_str()),
        (
            true,
            "sync-library-key: AAECAwQFBgcICQoLDA0ODw is there already\n"
        )
    );
    assert!(!other.succeeded);
    assert_eq!(
        fs::read(to.join("app/library-keys/AAECAwQFBgcICQoLDA0ODw")).expect("the key"),
        b"the key"
    );
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

#[test]
fn a_data_home_in_a_protected_data_folder_or_outside_var_tmp_is_refused() {
    let folder = scratch("refused");
    let from = data_home_with_a_key(&folder, b"the key");
    for protected in [
        "com.maoniva.notebook",
        "com.avinoam.notebook",
        "com.avinoam.notebook2",
        "com.avinoam.notebook-rust",
    ] {
        let to = folder.join(protected).join("data");
        let refused = copy_keys(&from, &to);
        assert!(!refused.succeeded, "{protected}");
        assert_eq!(
            refused.errors,
            format!(
                "sync-library-key: refused: {} lies in {protected}, a protected data folder \
                 (tools/protected-data-folders.txt)\n",
                to.display()
            )
        );
        assert!(!to.exists(), "{protected}");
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

#[test]
fn a_data_home_with_no_single_data_folder_holding_the_store_is_refused() {
    let folder = scratch("no-store");
    let from = folder.join("from");
    fs::create_dir_all(from.join("app/other-keys")).expect("a folder with no store");

    let refused = copy_keys(&from, &folder.join("to"));

    assert_eq!(
        (refused.succeeded, refused.errors),
        (
            false,
            format!(
                "sync-library-key: refused: {} holds no single data folder with library-keys in it, but 0\n",
                from.display()
            )
        )
    );
    assert!(!folder.join("to").exists());
    fs::remove_dir_all(&folder).expect("the scratch folder goes");
}

fn stand_in_store(folder: &Path, name: &str) -> PathBuf {
    let stand_in = folder.join(name);
    fs::create_dir_all(stand_in.join("library-keys")).expect("a stand-in store");
    fs::write(stand_in.join("library-keys/k1"), b"a stand-in key").expect("a stand-in key");
    stand_in
}

#[test]
fn a_data_folder_store_or_key_that_a_link_leads_out_of_the_from_data_home_is_not_read() {
    for (case, link, link_target, refused_path) in [
        ("data-folder", "app", "", "app/library-keys"),
        (
            "store",
            "app/library-keys",
            "library-keys",
            "app/library-keys",
        ),
        (
            "key",
            "app/library-keys/k1",
            "library-keys/k1",
            "app/library-keys/k1",
        ),
    ] {
        let folder = scratch(&format!("linked-out-of-from-{case}"));
        let stand_in = stand_in_store(&folder, "com.maoniva.standin");
        let from = folder.join("from");
        let link_path = from.join(link);
        fs::create_dir_all(link_path.parent().expect("a folder")).expect("the link's folder");
        std::os::unix::fs::symlink(stand_in.join(link_target), &link_path).expect("a link");

        let refused = copy_keys(&from, &folder.join("to"));

        assert_eq!(
            (refused.succeeded, refused.output.as_str(), refused.errors),
            (
                false,
                "",
                format!(
                    "sync-library-key: refused: {} leads out of {}, its data home\n",
                    from.join(refused_path).display(),
                    from.display()
                )
            ),
            "{case}"
        );
        assert!(!folder.join("to").exists(), "{case}");
        fs::remove_dir_all(&folder).expect("the scratch folder goes");
    }
}

#[test]
fn a_data_folder_or_store_that_a_link_leads_out_of_the_to_data_home_is_not_written() {
    for (case, link, link_target, refused_path) in [
        ("data-folder", "app", "", "app"),
        (
            "store",
            "app/library-keys",
            "library-keys",
            "app/library-keys",
        ),
    ] {
        let folder = scratch(&format!("linked-out-of-to-{case}"));
        let from = data_home_with_a_key(&folder, b"the key");
        let stand_in = folder.join("com.avinoam.standin");
        fs::create_dir_all(stand_in.join("library-keys")).expect("a stand-in store");
        let to = folder.join("to");
        let link_path = to.join(link);
        fs::create_dir_all(link_path.parent().expect("a folder")).expect("the link's folder");
        std::os::unix::fs::symlink(stand_in.join(link_target), &link_path).expect("a link");

        let refused = copy_keys(&from, &to);

        assert_eq!(
            (refused.succeeded, refused.output.as_str(), refused.errors),
            (
                false,
                "",
                format!(
                    "sync-library-key: refused: {} leads out of {}, its data home\n",
                    to.join(refused_path).display(),
                    to.display()
                )
            ),
            "{case}"
        );
        assert_eq!(
            fs::read_dir(stand_in.join("library-keys"))
                .expect("the stand-in store")
                .count(),
            0,
            "{case}"
        );
        fs::remove_dir_all(&folder).expect("the scratch folder goes");
    }
}
