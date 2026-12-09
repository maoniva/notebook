use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::PointerPhase;
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;
use notebook_test_support::{make_library_file, notes_of_lines};

use crate::support::{WIDE_WINDOW, items_in_groups, mouse, new_test_folder, open_library_file};

fn rounded_rects_drawn(host: &mut host_test::TestHost<NotebookApp>) -> Vec<Rect> {
    items_in_groups(host.force_frame())
        .into_iter()
        .filter_map(|(item, offset)| match item {
            drawing::DisplayItem::FillRoundedRect { rect, .. } => Some(Rect::new(
                Point::new(rect.origin.x + offset.x, rect.origin.y + offset.y),
                rect.size,
            )),
            _ => None,
        })
        .collect()
}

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
    let control = Rect::new(Point::new(582.0, 650.0), Size::new(36.0, 36.0));
    let shown = rounded_rects_drawn(&mut host).contains(&control);

    host.send_pointer(mouse(PointerPhase::Leave, -1.0, 670.0));
    host.advance_time(Duration::from_millis(300));
    host.refresh();

    assert!(shown);
    assert!(!rounded_rects_drawn(&mut host).contains(&control));
}
