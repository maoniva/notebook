use geometry::Point;
use host_contract::{InputOffset, InputRange, KeyState, ModifierKey, Modifiers, ScrollEvent};
use notebook_app::KeptValuesChangedAt;
use notebook_editor::OpenSidebars;

use crate::support::{WIDE_WINDOW, character_key, open_small_library_with, wheel};

fn type_key(
    host: &mut host_test::TestHost<notebook_app::NotebookApp>,
    character: &str,
    modifiers: Modifiers,
) {
    host.send_key(character_key(character, modifiers, KeyState::Pressed));
    host.send_key(character_key(character, modifiers, KeyState::Released));
    host.refresh();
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

    type_key(&mut host, "n", Modifiers::NONE);
    type_key(&mut host, "o", Modifiers::NONE);
    let after_typing = host.app().kept_values_changed_at();
    type_key(&mut host, "t", Modifiers::NONE);

    assert_eq!(host.app().kept_values_changed_at(), after_typing);

    host.compose(
        "に",
        InputRange {
            start: InputOffset(0),
            end: InputOffset(3),
        },
        Vec::new(),
    );
    host.refresh();
    let composing = host.app().kept_values_changed_at();
    assert_eq!(
        KeptValuesChangedAt {
            composition: after_typing.composition,
            ..composing
        },
        after_typing
    );
    assert!(composing.composition > after_typing.composition);

    host.end_composing();
    host.send_scroll(ScrollEvent {
        position: Point::new(600.0, 350.0),
        ..wheel(-3.0)
    });
    host.refresh();
    let scrolled = host.app().kept_values_changed_at();
    assert!(scrolled.info_sidebar_notes > composing.info_sidebar_notes);

    type_key(&mut host, "n", Modifiers::NONE.with(ModifierKey::Control));
    let new_note = host.app().kept_values_changed_at();
    assert!(new_note.info_sidebar_look > scrolled.info_sidebar_look);

    type_key(&mut host, "f", Modifiers::NONE.with(ModifierKey::Control));
    type_key(&mut host, "q", Modifiers::NONE);
    let searching = host.app().kept_values_changed_at();
    assert!(searching.search_text > new_note.search_text);
}
