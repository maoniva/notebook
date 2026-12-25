use std::path::{Path, PathBuf};

use notebook_model::NoteOrder;
use notebook_test_support::{
    Recipe, report_sync_library, save_note_order, save_viewport_anchor, time_layout_settings,
    time_note_list, time_notebook_switching, time_reads, time_saves, time_saving_while_pulling,
    time_search, time_sidebars, time_slice_writes, time_unchanged_frames,
};

use crate::support::new_test_folder;

type Measuring = fn(&Path) -> Result<(), String>;

const MEASURING_PROGRAMS: [(&str, Measuring); 13] = [
    ("measure-reading", |file| {
        time_reads(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-saving", |file| {
        time_saves(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-slice-writing", |file| {
        time_slice_writes(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-note-list", |file| {
        time_note_list(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-search", |file| {
        time_search(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-sidebars", |file| {
        time_sidebars(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-unchanged-frames", |file| {
        time_unchanged_frames(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-layout-settings", |file| {
        time_layout_settings(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-notebook-switching", |file| {
        time_notebook_switching(file.to_path_buf(), &mut Vec::new())
    }),
    ("measure-saving-while-pulling", |file| {
        time_saving_while_pulling(file, file, &mut Vec::new())
    }),
    ("save-note-order", |file| {
        save_note_order(file, NoteOrder::Written)
    }),
    ("save-viewport-anchor", |file| {
        save_viewport_anchor(&Recipe::SMALL, file, 1, 1)
    }),
    ("read-sync-library", |file| {
        report_sync_library(file, &mut Vec::new())
    }),
];

#[test]
fn every_measuring_program_refuses_a_library_file_in_a_protected_data_folder_and_makes_nothing() {
    let folder = new_test_folder();
    let stand_in_data_folder = folder.path().join("share/com.avinoam.notebook");
    let library_file = stand_in_data_folder.join("library.sqlite");
    for (program, measure) in MEASURING_PROGRAMS {
        let refusal = measure(&library_file);

        assert_eq!(
            refusal,
            Err(format!(
                "{} lies in com.avinoam.notebook, a protected data folder, where no measuring program reads or \
                 writes",
                library_file.display()
            )),
            "{program}"
        );
        assert!(!stand_in_data_folder.exists(), "{program}");
    }
}

#[test]
fn a_library_file_reached_through_a_link_into_a_protected_data_folder_is_refused() {
    let folder = new_test_folder();
    let stand_in_data_folder = folder.path().join("share/com.maoniva.notebook");
    std::fs::create_dir_all(&stand_in_data_folder).unwrap();
    std::os::unix::fs::symlink(&stand_in_data_folder, folder.path().join("notes")).unwrap();
    let library_file: PathBuf = folder.path().join("notes/library.sqlite");

    let refusal = time_reads(library_file.clone(), &mut Vec::new());

    assert_eq!(
        refusal,
        Err(format!(
            "{} lies in com.maoniva.notebook, a protected data folder, where no measuring program reads or writes",
            library_file.display()
        ))
    );
    assert_eq!(std::fs::read_dir(&stand_in_data_folder).unwrap().count(), 0);
}
