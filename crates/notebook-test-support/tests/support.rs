use std::path::{Path, PathBuf};

use notebook_library::OpenLibrary;
use notebook_model::{Id, NotebookId, Time};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest, NotebookToPut, Save,
};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{ScratchFolder, ScriptFailure, make_library_file, run_script};

/// A new, empty folder under the worktree's scratch folder for one test's files, removed when the test passes.
pub fn new_test_folder() -> ScratchFolder {
    ScratchFolder::new("tests/notebook-test-support").expect("the test folder is made")
}

/// A notebook called `name`, whose id is made of `number`.
pub fn notebook_to_put(number: u8, name: &str) -> NotebookToPut {
    NotebookToPut {
        id: NotebookId::new(Id::from_bytes([number; 16])),
        name: name.to_owned(),
        created: Time::from_unix_millis(i64::from(number)),
    }
}

/// A library of `content`, written to a file in `folder` and opened at `now`.
pub fn library_opened_with(content: Save, folder: &ScratchFolder, now: Time) -> OpenLibrary {
    make_library_file(content, &library_path(folder)).expect("the library file");
    library_opened_again(folder, now)
}

/// The library [`library_opened_with`] wrote in `folder`, opened at `now`.
pub fn library_opened_again(folder: &ScratchFolder, now: Time) -> OpenLibrary {
    let storage = start_storage_thread().expect("storage");
    let mut library = OpenLibrary::open(storage, library_path(folder));
    library.read_at_launch(LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: FingerprintedTextLayoutEnvironment {
            text_width: 640,
            text_size: 17,
            layout_fingerprint: *b"launched",
        },
        blocks_before: 10,
        blocks_after: 10,
        now,
    });
    library.wait_for_replies();
    library
}

fn library_path(folder: &ScratchFolder) -> PathBuf {
    folder.path().join("library.sqlite")
}

/// Removes the library a script that failed on purpose kept on disk.
pub fn remove_kept_library(failure: &ScriptFailure) {
    if let Some(folder) = failure
        .kept_library
        .as_ref()
        .and_then(|library| library.parent())
    {
        std::fs::remove_dir_all(folder).expect("the kept library is removed");
    }
}

/// The path a script of this name has beside the crate's scripts, though no file need lie there.
pub fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("scripts/{name}.script"))
}

/// The failure of the script `text`, from its line on, once the library it kept is removed.
pub fn failure_of(name: &str, text: &str) -> String {
    let path = script_path(name);
    let failure = run_script(&path, text).expect_err("the script fails");
    remove_kept_library(&failure);
    let message = failure.to_string();
    let prefix = format!("{}:", path.display());
    message
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("the failure {message:?} names the file"))
        .to_owned()
}
