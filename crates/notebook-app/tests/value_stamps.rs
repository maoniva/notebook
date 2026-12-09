//! A stamp is the one sign of a value written only when it changed: a frame looks the same whether an equal value was
//! written again or not, so these tests read the stamps through `NotebookApp::kept_values_changed_at`.

use geometry::Point;
use host_contract::{InputOffset, InputRange, ModifierKey, Modifiers, ScrollEvent};
use notebook_app::KeptValuesChangedAt;
use notebook_editor::OpenSidebars;

use crate::support::{WIDE_WINDOW, open_small_library_with, type_key, wheel};

const fn stamps(
    composition: u64,
    search_text: u64,
    info_sidebar_notes: u64,
    info_sidebar_look: u64,
) -> KeptValuesChangedAt {
    KeptValuesChangedAt {
        composition,
        search_text,
        info_sidebar_notes,
        info_sidebar_look,
    }
}

#[test]
fn keys_that_change_none_of_the_kept_values_leave_their_stamps_and_a_change_shows_in_its_frame() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| {
        app.with_sidebars_at_first_launch(OpenSidebars {
            notes: false,
            info: true,
        })
    });
    host.set_window_focus(true);
    host.refresh();
    let control = Modifiers::NONE.with(ModifierKey::Control);
    let mut seen = Vec::new();

    type_key(&mut host, "n", Modifiers::NONE);
    seen.push(("a key typed", host.app().kept_values_changed_at()));
    type_key(&mut host, "o", Modifiers::NONE);
    seen.push(("another key typed", host.app().kept_values_changed_at()));
    host.compose(
        "に",
        InputRange {
            start: InputOffset(0),
            end: InputOffset(3),
        },
        Vec::new(),
    );
    host.refresh();
    seen.push(("composing begun", host.app().kept_values_changed_at()));
    host.end_composing();
    host.refresh();
    seen.push(("composing ended", host.app().kept_values_changed_at()));
    host.send_scroll(ScrollEvent {
        position: Point::new(600.0, 350.0),
        ..wheel(-3.0)
    });
    host.refresh();
    seen.push(("scrolled", host.app().kept_values_changed_at()));
    type_key(&mut host, "n", control);
    seen.push(("a new note made", host.app().kept_values_changed_at()));
    type_key(&mut host, "f", control);
    seen.push(("search started", host.app().kept_values_changed_at()));
    type_key(&mut host, "q", Modifiers::NONE);
    seen.push(("a letter searched for", host.app().kept_values_changed_at()));

    assert_eq!(
        seen,
        [
            ("a key typed", stamps(1, 1, 84, 68)),
            ("another key typed", stamps(1, 1, 84, 68)),
            ("composing begun", stamps(90, 1, 84, 68)),
            ("composing ended", stamps(92, 1, 84, 68)),
            ("scrolled", stamps(92, 1, 97, 68)),
            ("a new note made", stamps(92, 1, 102, 101)),
            ("search started", stamps(92, 1, 102, 101)),
            ("a letter searched for", stamps(92, 122, 102, 101)),
        ]
    );
}
