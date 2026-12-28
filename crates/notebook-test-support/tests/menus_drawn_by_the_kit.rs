use std::time::Duration;

use geometry::Size;
use host_contract::{
    Appearance, Frame, HostState, Key, KeyEvent, KeyState, Menus, Modifiers, NamedKey,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase,
};
use host_test::{TestHost, macos_desktop_state};
use notebook_app::NotebookApp;
use notebook_editor::OpenSidebars;
use notebook_model::Time;
use notebook_test_support::{
    FrameWatch, MenuSight, Recipe, ScratchFolder, SeenMenu, WatchedApp, WatchedNotebook,
    make_generated_library, start_storage_that_answers_at_once,
};

use crate::support::new_test_folder;

const FILTER_BUTTON: &str = "notes sidebar note list filter";
const NEW_IDS_SEED: u64 = 1;
const REFRESH: Duration = Duration::from_millis(16);

struct MenusSeen {
    sight: MenuSight,
    seen: Vec<SeenMenu>,
}

impl FrameWatch for MenusSeen {
    fn frame_drawn(&mut self, app: &NotebookApp, frame: &Frame) {
        self.seen.push(self.sight.look(app, frame));
    }
}

type Host = TestHost<WatchedApp<MenusSeen>>;

fn on_a_platform_with_menus() -> HostState {
    let mut state = macos_desktop_state(Size::new(1200.0, 700.0));
    state.abilities.menus = Menus::Platform;
    state
}

fn watched_app(folder: &ScratchFolder) -> WatchedApp<MenusSeen> {
    let path = folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &path).expect("the small library is made");
    let storage = start_storage_that_answers_at_once().expect("storage");
    let app = NotebookApp::new(
        storage,
        path,
        Time::from_unix_millis(1_790_000_000_000),
        NEW_IDS_SEED,
    )
    .with_sidebars_at_first_launch(OpenSidebars {
        notes: true,
        info: false,
    });
    WatchedApp::new(
        WatchedNotebook::Plain(app),
        MenusSeen {
            sight: MenuSight::of_button(FILTER_BUTTON),
            seen: Vec::new(),
        },
    )
}

fn last_seen(host: &Host) -> SeenMenu {
    *host.app().watch().seen.last().expect("a frame was drawn")
}

fn click_filter_button(host: &mut Host) {
    host.refresh();
    let position = last_seen(host).button_middle.expect("the button shows");
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        host.send_pointer(PointerEvent {
            pointer: PointerId(0),
            kind: PointerKind::Mouse,
            phase,
            position,
            button: Some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        });
    }
}

fn refresh_until_at_rest(host: &mut Host) -> Vec<bool> {
    let seen_before = host.app().watch().seen.len();
    for _ in 0..60 {
        host.advance_time(REFRESH);
        host.refresh();
    }
    host.app().watch().seen[seen_before..]
        .iter()
        .map(|seen| seen.shows)
        .collect()
}

#[test]
fn an_app_told_to_draw_its_menus_draws_them_where_the_platform_would_show_its_own() {
    let folder = new_test_folder();
    let mut host = TestHost::new(
        watched_app(&folder).drawing_its_menus(),
        on_a_platform_with_menus(),
    );

    click_filter_button(&mut host);
    let opening = refresh_until_at_rest(&mut host);

    assert!(host.platform_menu().is_none());
    assert_eq!(opening.last(), Some(&true));

    let mut in_the_dark = on_a_platform_with_menus();
    in_the_dark.preferences.appearance = Appearance::Dark;
    host.set_state(in_the_dark);
    host.refresh();
    assert!(last_seen(&host).shows);
}

#[test]
fn an_app_left_as_it_is_leaves_its_menus_to_the_platform_and_no_frame_shows_one() {
    let folder = new_test_folder();
    let mut host = TestHost::new(watched_app(&folder), on_a_platform_with_menus());

    click_filter_button(&mut host);
    let opening = refresh_until_at_rest(&mut host);

    assert!(host.platform_menu().is_some());
    assert!(!opening.contains(&true));
}

#[test]
fn a_dismissed_menu_is_seen_until_it_has_faded_out() {
    let folder = new_test_folder();
    let mut host = TestHost::new(
        watched_app(&folder).drawing_its_menus(),
        on_a_platform_with_menus(),
    );
    click_filter_button(&mut host);
    refresh_until_at_rest(&mut host);

    for state in [KeyState::Pressed, KeyState::Released] {
        host.send_key(KeyEvent {
            key: Key::Named(NamedKey::Escape),
            text: None,
            state,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    let closing = refresh_until_at_rest(&mut host);

    assert_eq!(closing.first(), Some(&true));
    assert_eq!(closing.last(), Some(&false));
    assert!(closing.is_sorted_by_key(|shows| !shows));
}
