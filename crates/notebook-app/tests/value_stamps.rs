use std::time::Duration;

use geometry::Point;
use host_contract::{InputOffset, InputRange, ModifierKey, Modifiers, PointerPhase, ScrollEvent};
use host_test::TestHost;
use notebook_app::{KeptValuesChangedAt, NotebookApp};
use notebook_editor::OpenSidebars;

use crate::support::{
    WIDE_WINDOW, described_control, mouse, open_small_library_with, type_key, wheel,
};

const fn stamps(
    composition: u64,
    search_text: u64,
    settings_in_effect: u64,
    info_sidebar_notes: u64,
    info_sidebar_look: u64,
) -> KeptValuesChangedAt {
    KeptValuesChangedAt {
        composition,
        search_text,
        settings_in_effect,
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

    seen.push(("before typing", host.app().kept_values_changed_at()));
    type_key(&mut host, "n", Modifiers::NONE);
    seen.push((
        "a key typed, dating its note anew",
        host.app().kept_values_changed_at(),
    ));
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
    type_key(&mut host, "=", control);
    seen.push(("a larger text size", host.app().kept_values_changed_at()));
    type_key(&mut host, "f", control);
    seen.push(("search started", host.app().kept_values_changed_at()));
    type_key(&mut host, "q", Modifiers::NONE);
    seen.push(("a letter searched for", host.app().kept_values_changed_at()));

    assert_eq!(
        seen,
        [
            ("before typing", stamps(1, 1, 8, 73, 72)),
            ("a key typed, dating its note anew", stamps(1, 1, 8, 94, 72)),
            ("another key typed", stamps(1, 1, 8, 94, 72)),
            ("composing begun", stamps(100, 1, 8, 94, 72)),
            ("composing ended", stamps(102, 1, 8, 94, 72)),
            ("scrolled", stamps(102, 1, 8, 107, 72)),
            ("a new note made", stamps(102, 1, 8, 112, 111)),
            ("a larger text size", stamps(102, 1, 119, 121, 111)),
            ("search started", stamps(102, 1, 119, 121, 111)),
            ("a letter searched for", stamps(102, 141, 119, 121, 111)),
        ]
    );
}

#[test]
fn a_change_of_the_mode_changes_the_settings_in_effect_and_leaves_the_layout_settings_unchanged() {
    let (mut host, _library_folder) = open_small_library_with(WIDE_WINDOW, |app| app);
    host.refresh();
    type_key(&mut host, ",", Modifiers::NONE.with(ModifierKey::Control));
    host.advance_time(Duration::from_millis(400));
    host.refresh();
    let changed_at = |host: &TestHost<NotebookApp>| {
        (
            host.app().kept_values_changed_at().settings_in_effect,
            host.app().layout_settings_changed_at(),
        )
    };
    let (settings_before, layout_settings_before) = changed_at(&host);

    let dark = described_control(&host, "settings pane mode dark").rect;
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        let _ = host.send_pointer(mouse(phase, dark.origin.x + 5.0, dark.origin.y + 5.0));
    }
    host.refresh();
    let (settings_after_dark, layout_settings_after_dark) = changed_at(&host);
    assert!(settings_after_dark > settings_before);
    assert_eq!(layout_settings_after_dark, layout_settings_before);

    type_key(&mut host, "=", Modifiers::NONE.with(ModifierKey::Control));
    assert!(changed_at(&host).1 > layout_settings_after_dark);
}
