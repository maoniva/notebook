use geometry::{Point, Rect, Size};
use host_contract::{
    EditMenu, Haptics, HostAbilities, HostPlatform, KeyConventions, PasteControl, PointerKind,
    Scrolling, Sheets, SpellChecker,
};
use interface_kit::Theme;
use notebook_editor::{NamedAction, action_named};
use notebook_model::{Formats, Kind};
use notebook_toolbar::{FINGER_CONTROLS, MOUSE_CONTROLS, SelectionHolds, Toolbar, ToolbarState};
use text_layout::Fonts;

const ROOM: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0));

fn toolbar_for(pointer: PointerKind, edit_menu: EditMenu, width: f32) -> (Toolbar, Fonts) {
    toolbar_on(abilities_of(pointer, edit_menu), width)
}

const fn abilities_of(pointer: PointerKind, edit_menu: EditMenu) -> HostAbilities {
    HostAbilities {
        primary_pointer: pointer,
        draws_caret: false,
        draws_selection: false,
        handles_selection_gestures: false,
        scrolling: Scrolling::AppMomentum,
        key_conventions: KeyConventions::ControlKey,
        haptics: Haptics::NotPlayed,
        edit_menu,
        menus: host_contract::Menus::Drawn,
        alerts: host_contract::Alerts::Drawn,
        day_pickers: host_contract::DayPickers::Drawn,
        paste_control: PasteControl::Drawn,
        segmented_controls: host_contract::SegmentedControls::Drawn,
        covered_top: host_contract::CoveredTop::Backed,
        secrets: host_contract::Secrets::Unavailable,
        window_growth: host_contract::WindowGrowth::EitherSide,
        spell_checker: SpellChecker::None,
        sheets: Sheets::NotShown,
        held_rows: host_contract::HeldRows::TimedByApp,
        text_look_up: host_contract::TextLookUp::None,
        settings_platform: "linux",
        host_platform: host_contract::HostPlatform::Linux,
    }
}

fn toolbar_on(abilities: HostAbilities, width: f32) -> (Toolbar, Fonts) {
    let mut fonts = Fonts::bundled();
    let mut toolbar = Toolbar::new(&mut fonts, Theme::LIGHT, abilities);
    toolbar.arrange_within(width);
    toolbar.place_at(Point::new(10.0, 20.0), ROOM, 0.0);
    (toolbar, fonts)
}

fn described(toolbar: &Toolbar) -> Vec<String> {
    toolbar
        .control_standings()
        .into_iter()
        .map(|(name, standing)| {
            let state = match (standing.on, standing.enabled) {
                (true, _) => " on",
                (false, false) => " disabled",
                (false, true) => "",
            };
            format!("{name}{state}")
        })
        .collect()
}

#[test]
fn every_toolbar_control_names_an_action_from_the_table_or_is_the_list_or_more_control() {
    for control in FINGER_CONTROLS.iter().chain(MOUSE_CONTROLS) {
        assert!(
            matches!(control.name, "list" | "more") || action_named(control.name).is_some(),
            "{} names no action",
            control.name
        );
    }
}

#[test]
fn a_mouse_has_the_list_control_indents_formats_and_headings_and_no_more_control_without_an_edit_menu()
 {
    let (mut toolbar, mut fonts) = toolbar_for(PointerKind::Mouse, EditMenu::None, 800.0);
    toolbar.show_state(
        &mut fonts,
        ToolbarState {
            kind: Some(Kind::Body),
            ..ToolbarState::default()
        },
    );
    assert_eq!(
        described(&toolbar),
        [
            "list next bullet",
            "outdent",
            "indent",
            "bold",
            "italic",
            "underline",
            "strikethrough",
            "large heading",
            "small heading",
            "body on",
        ]
    );
    assert_eq!(toolbar.size(), Size::new(326.0, 36.0));
}

#[test]
fn a_finger_has_the_clipboard_words_while_they_apply_undo_redo_and_more() {
    let (mut toolbar, mut fonts) = toolbar_for(
        PointerKind::Finger,
        EditMenu::OnRequest("Open iOS Menu"),
        358.0,
    );
    toolbar.show_state(
        &mut fonts,
        ToolbarState {
            kind: Some(Kind::Body),
            formats: Formats::BOLD,
            can_undo: true,
            selection: SelectionHolds::Characters,
            clipboard_holds_paste: true,
            ..ToolbarState::default()
        },
    );
    assert_eq!(
        described(&toolbar),
        [
            "cut",
            "copy",
            "paste",
            "bold on",
            "italic",
            "underline",
            "strikethrough",
            "list next bullet",
            "outdent",
            "indent",
            "large heading",
            "small heading",
            "body on",
            "select all",
            "undo",
            "redo disabled",
            "more",
        ]
    );
    assert_eq!(toolbar.size(), Size::new(358.0, 50.0));
    toolbar.show_state(
        &mut fonts,
        ToolbarState {
            selection: SelectionHolds::WholeNote,
            ..ToolbarState::default()
        },
    );
    assert_eq!(&described(&toolbar)[..3], ["cut", "copy", "bold"]);
    assert!(!described(&toolbar).contains(&"select all".to_owned()));
}

#[test]
fn paste_is_the_platforms_only_where_the_kit_picks_the_platforms_paste_control() {
    let with_the_platforms = HostAbilities {
        paste_control: PasteControl::Platform,
        ..abilities_of(PointerKind::Finger, EditMenu::OnRequest("Open iOS Menu"))
    };
    let (mut on_linux, _) = toolbar_on(with_the_platforms, 700.0);
    let (mut on_an_iphone, _) = toolbar_on(
        HostAbilities {
            host_platform: HostPlatform::Ios,
            ..with_the_platforms
        },
        700.0,
    );
    let (mut on_an_iphone_without_one, _) = toolbar_on(
        HostAbilities {
            host_platform: HostPlatform::Ios,
            paste_control: PasteControl::Drawn,
            ..with_the_platforms
        },
        700.0,
    );

    assert_eq!(on_linux.press("paste"), Some(NamedAction::Paste));
    assert_eq!(on_an_iphone.press("paste"), None);
    assert_eq!(
        on_an_iphone_without_one.press("paste"),
        Some(NamedAction::Paste)
    );
}

#[test]
fn the_list_control_gives_bullet_dash_numbered_checkbox_and_none_in_turn() {
    let (mut toolbar, mut fonts) = toolbar_for(PointerKind::Mouse, EditMenu::None, 800.0);
    let mut given = Vec::new();
    for kind in [
        Some(Kind::Body),
        Some(Kind::Bullet),
        Some(Kind::Dash),
        Some(Kind::Numbered),
        Some(Kind::Checkbox { checked: true }),
        None,
    ] {
        toolbar.show_state(
            &mut fonts,
            ToolbarState {
                kind,
                ..ToolbarState::default()
            },
        );
        let shown = described(&toolbar)[0].clone();
        given.push((shown, toolbar.press("list")));
    }
    assert_eq!(
        given,
        [
            (
                "list next bullet".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Bullet))
            ),
            (
                "list next dash".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Dash))
            ),
            (
                "list next numbered".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Numbered))
            ),
            (
                "list next checkbox".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Checkbox {
                    checked: false
                }))
            ),
            (
                "list next none".to_owned(),
                Some(NamedAction::SetKind(Kind::Body))
            ),
            (
                "list next bullet".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Bullet))
            ),
        ]
    );
}

#[test]
fn the_more_control_opens_a_menu_8_below_the_bar_and_pressed_again_by_a_key_closes_it() {
    let (mut toolbar, _) = toolbar_for(
        PointerKind::Finger,
        EditMenu::OnRequest("Open iOS Menu"),
        700.0,
    );
    assert_eq!(toolbar.press("more"), None);
    let menu = toolbar.open_menu().expect("an open menu").clone();
    assert_eq!(menu.item.label(), "Open iOS Menu");
    assert_eq!(menu.rect().size, Size::new(145.0, 50.0));
    assert!((menu.top_left.y - 78.0).abs() < f32::EPSILON);
    assert!((menu.top_left.x - 451.0).abs() < f32::EPSILON, "{menu:?}");

    assert_eq!(toolbar.press("more"), None);
    assert_eq!(toolbar.open_menu(), None);
}

#[test]
fn the_menu_of_a_scrolled_row_ends_where_the_more_control_does_inside_the_bar() {
    let (mut toolbar, _) = toolbar_for(
        PointerKind::Finger,
        EditMenu::OnRequest("Open iOS Menu"),
        358.0,
    );
    toolbar.press("more");
    let left_when_scrolled = |toolbar: &mut Toolbar, row_offset| {
        toolbar.place_at(Point::new(10.0, 20.0), ROOM, row_offset);
        toolbar.open_menu().expect("an open menu").top_left.x
    };
    assert_eq!(
        [
            left_when_scrolled(&mut toolbar, 200.0),
            left_when_scrolled(&mut toolbar, 234.0)
        ],
        [223.0, 217.0]
    );
}
