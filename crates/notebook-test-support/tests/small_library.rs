use notebook_model::{Kind, Time};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest, RequestNumber, StorageAnswer,
    StorageRequest,
};
use notebook_store_sqlite::start_storage_thread;
use notebook_test_support::{GeneratedLibraryError, Recipe, make_generated_library};

use crate::support::new_test_folder;

const fn launch_request() -> LaunchRequest {
    LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: FingerprintedTextLayoutEnvironment {
            text_width: 640,
            text_size: 17,
            layout_fingerprint: *b"fonts-01",
        },
        blocks_before: 1_000,
        blocks_after: 1_000,
        now: Time::from_unix_millis(1_790_000_000_000),
    }
}

fn read_at_launch(path: &std::path::Path) -> notebook_store::LaunchedNotebook {
    let storage = start_storage_thread().expect("the storage thread starts");
    let requests = [
        StorageRequest::Open(path.to_path_buf()),
        StorageRequest::ReadAtLaunch(launch_request()),
        StorageRequest::Close,
    ];
    for (number, request) in (1..).zip(requests) {
        storage
            .send(RequestNumber(number), request)
            .expect("storage is running");
    }
    let answers: Vec<StorageAnswer> = (0..3)
        .map(|_| {
            let reply = storage.wait_for_reply().expect("storage replies");
            reply.answer.expect("storage answers")
        })
        .collect();
    let [_, StorageAnswer::ReadAtLaunch(Some(notebook)), _] = answers.as_slice() else {
        panic!("the launch read found no notebook: {answers:?}");
    };
    (**notebook).clone()
}

#[test]
fn the_small_library_reads_back_as_its_recipe_wrote_it() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");

    let notebook = read_at_launch(&path);

    assert_eq!(notebook.name, "Small generated notebook");
    let block_counts: Vec<u64> = notebook.notes.iter().map(|note| note.block_count).collect();
    assert_eq!(block_counts, [9, 7, 8, 12]);
    let first = &notebook.blocks[0].block;
    assert_eq!(
        first.text(),
        "Morning — made under read new cold rendezvous started before naïve über large crème."
    );
    assert_eq!(first.kind(), Kind::SmallHeading);
    assert_eq!((first.indent().get(), first.spans().len()), (0, 1));
    let content = Recipe::SMALL.content();
    let read_back: Vec<_> = notebook
        .blocks
        .iter()
        .map(|note_block| note_block.block.clone())
        .collect();
    let written: Vec<_> = content
        .blocks
        .iter()
        .map(|note_block| note_block.block.clone())
        .collect();
    assert_eq!(read_back, written);
}

#[test]
fn a_library_inside_an_apps_data_folder_is_refused_and_nothing_is_written() {
    let folder = new_test_folder();
    for data_folder in [
        "com.avinoam.notebook",
        "com.avinoam.notebook2",
        "com.avinoam.notebook-rust",
        "com.maoniva.notebook",
    ] {
        let path = folder.path().join(data_folder).join("library.sqlite");

        let refusal = make_generated_library(&Recipe::SMALL, &path);

        assert!(
            matches!(&refusal, Err(GeneratedLibraryError::InAppDataFolder(refused)) if *refused == path),
            "{refusal:?}"
        );
        assert!(!folder.path().join(data_folder).exists());
    }
}

#[test]
fn a_library_reached_through_a_link_into_an_apps_data_folder_is_refused_and_nothing_there_changes()
{
    let folder = new_test_folder();
    let stand_in_data_folder = folder.path().join("share/com.avinoam.notebook");
    std::fs::create_dir_all(&stand_in_data_folder).unwrap();
    for name in ["library.sqlite", "library.sqlite-wal", "library.sqlite-shm"] {
        std::fs::write(stand_in_data_folder.join(name), b"real notes").unwrap();
    }
    std::os::unix::fs::symlink(&stand_in_data_folder, folder.path().join("x")).unwrap();
    let path = folder.path().join("x/library.sqlite");

    let refusal = make_generated_library(&Recipe::SMALL, &path);

    assert!(
        matches!(&refusal, Err(GeneratedLibraryError::InAppDataFolder(refused)) if *refused == path),
        "{refusal:?}"
    );
    let mut names: Vec<String> = std::fs::read_dir(&stand_in_data_folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["library.sqlite", "library.sqlite-shm", "library.sqlite-wal"]
    );
    for name in &names {
        assert_eq!(
            std::fs::read(stand_in_data_folder.join(name)).unwrap(),
            b"real notes"
        );
    }
}

#[test]
fn a_library_goes_under_var_tmp_in_a_folder_for_its_library_file_version_and_tables_unless_told_otherwise()
 {
    assert_eq!(
        Recipe::SMALL.default_path(),
        std::path::Path::new(
            "/var/tmp/notebook-rust/generated-libraries/version-19-2df09cdc/small.sqlite"
        )
    );
    assert_eq!(
        Recipe::LARGE.default_path(),
        std::path::Path::new(
            "/var/tmp/notebook-rust/generated-libraries/version-19-2df09cdc/large.sqlite"
        )
    );
}

#[test]
fn a_recipe_makes_the_same_library_file_to_the_byte_every_time() {
    let test_folder = new_test_folder();
    for recipe in Recipe::ALL {
        let made = |name: &str| {
            let path = test_folder
                .path()
                .join(format!("{}-{name}.sqlite", recipe.name));
            make_generated_library(&recipe, &path).expect("the library is made");
            std::fs::read(path).expect("the library file is read")
        };

        assert!(
            made("first") == made("second"),
            "the {} library differs",
            recipe.name
        );
    }
}
