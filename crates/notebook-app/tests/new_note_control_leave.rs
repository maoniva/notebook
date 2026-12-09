use std::time::Duration;

use host_contract::PointerPhase;
use notebook_editor::OpenSidebars;
use notebook_test_support::{make_library_file, notes_of_lines};

use crate::support::{WIDE_WINDOW, mouse, new_test_folder, open_library_file};

#[test]
fn the_new_note_control_fades_out_when_the_mouse_leaves_the_window_past_an_open_sidebar() {
    let test_folder = new_test_folder();
    let path = test_folder.path().join("library.sqlite");
    make_library_file(notes_of_lines(&["Milk\nBread"]), &path).expect("the library is made");
    let mut host = open_library_file(&path, WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: true,
            info: false,
        })
    });
    host.refresh();
    host.send_pointer(mouse(PointerPhase::Move, 100.0, 670.0));
    host.advance_time(Duration::from_millis(300));
    host.refresh();
    let shown = host.app().drawn_controls();

    host.send_pointer(mouse(PointerPhase::Leave, -1.0, 670.0));
    host.advance_time(Duration::from_millis(300));
    host.refresh();

    assert_eq!(shown.len(), 1);
    assert_eq!(host.app().drawn_controls(), Vec::new());
}
