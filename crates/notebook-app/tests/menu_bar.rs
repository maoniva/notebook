use std::time::Duration;

use host_contract::{HostRequest, Key, KeyEvent, KeyState, Modifiers, NamedKey};
use host_test::{TestHost, macos_desktop_state};
use interface_kit::{ControlState, DescribesControls};
use notebook_app::NotebookApp;

use crate::support::{WIDE_WINDOW, open_small_library_on};

fn label_with_the_focus(host: &TestHost<NotebookApp>) -> Option<String> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.states.contains(ControlState::Focused))
        .map(|description| description.label.clone())
}

#[test]
fn cut_and_paste_the_host_sends_with_the_focus_on_the_note_list_do_nothing() {
    let (mut host, _library_folder) = open_small_library_on(macos_desktop_state(WIDE_WINDOW));
    host.set_window_focus(true);
    host.refresh();
    host.choose_menu_bar_item("Select All");
    host.choose_menu_bar_item("Find");
    host.refresh();
    host.advance_time(Duration::from_millis(600));
    host.refresh();
    assert_eq!(label_with_the_focus(&host).as_deref(), Some("Search"));
    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Named(NamedKey::Tab),
            state,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        });
    }
    host.refresh();
    assert_eq!(label_with_the_focus(&host).as_deref(), Some("Note List"));
    let selected = host.app().selection();
    assert!(selected.is_some_and(|selection| !selection.is_caret()));
    host.take_requests();

    host.choose_menu_bar_item("Cut");
    host.choose_menu_bar_item("Paste");

    assert_eq!(host.app().selection(), selected);
    assert!(
        !host
            .take_requests()
            .iter()
            .any(|request| matches!(request, HostRequest::Service { .. }))
    );
}
