use geometry::{Point, Rect, Size};
use host_contract::{
    EditMenu, Haptics, HostAbilities, HostTime, KeyConventions, Modifiers, PasteControl,
    PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase, Scrolling,
};
use interface_kit::Theme;
use notebook_editor::{NamedAction, action_named};
use notebook_model::{Formats, Kind};
use notebook_toolbar::{
    FINGER_CONTROLS, MOUSE_CONTROLS, SelectionHolds, Toolbar, ToolbarResponse, ToolbarState,
};
use text_layout::Fonts;

const ROOM: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0));

fn toolbar_for(pointer: PointerKind, edit_menu: EditMenu, width: f32) -> (Toolbar, Fonts) {
    let mut fonts = Fonts::bundled();
    let abilities = HostAbilities {
        primary_pointer: pointer,
        draws_caret: false,
        draws_selection: false,
        handles_selection_gestures: false,
        scrolling: Scrolling::AppMomentum,
        key_conventions: KeyConventions::ControlKey,
        haptics: Haptics::NotPlayed,
        edit_menu,
        paste_control: PasteControl::Drawn,
        covered_top: host_contract::CoveredTop::Backed,
        secrets: host_contract::Secrets::Unavailable,
        window_growth: host_contract::WindowGrowth::EitherSide,
    };
    let mut toolbar = Toolbar::new(&mut fonts, Theme::LIGHT, abilities);
    toolbar.arrange_within(width);
    toolbar.place_at(Point::new(10.0, 20.0), ROOM);
    (toolbar, fonts)
}

const fn pressing(kind: PointerKind, phase: PointerPhase, point: Point) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind,
        phase,
        position: point,
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

fn press_control(toolbar: &mut Toolbar, kind: PointerKind, name: &str) -> ToolbarResponse {
    let (_, rect) = toolbar
        .control_rects()
        .into_iter()
        .find(|(each, _)| *each == name)
        .unwrap_or_else(|| panic!("no control {name} in the bar"));
    let middle = Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    );
    toolbar.handle_pointer(
        &pressing(kind, PointerPhase::Down, middle),
        HostTime::default(),
    );
    toolbar.handle_pointer(
        &pressing(kind, PointerPhase::Up, middle),
        HostTime::default(),
    )
}

fn described(toolbar: &Toolbar) -> Vec<String> {
    toolbar
        .control_looks()
        .into_iter()
        .map(|(name, look)| {
            let state = match (look.on, look.enabled) {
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
fn the_list_control_gives_bullet_numbered_checkbox_and_none_in_turn() {
    let (mut toolbar, mut fonts) = toolbar_for(PointerKind::Mouse, EditMenu::None, 800.0);
    let mut given = Vec::new();
    for kind in [
        Some(Kind::Body),
        Some(Kind::Bullet),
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
        given.push((
            shown,
            press_control(&mut toolbar, PointerKind::Mouse, "list").action,
        ));
    }
    assert_eq!(
        given,
        [
            (
                "list next bullet".to_owned(),
                Some(NamedAction::ToggleListKind(Kind::Bullet))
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
fn the_more_control_opens_a_menu_8_below_the_bar_which_a_press_on_the_bar_closes() {
    let (mut toolbar, _) = toolbar_for(
        PointerKind::Finger,
        EditMenu::OnRequest("Open iOS Menu"),
        700.0,
    );
    let opened = press_control(&mut toolbar, PointerKind::Finger, "more");
    assert_eq!(opened.action, None);
    assert!(opened.redraw);
    let menu = toolbar.open_menu().expect("an open menu").clone();
    assert_eq!(menu.item.label(), "Open iOS Menu");
    assert_eq!(menu.rect().size, Size::new(145.0, 50.0));
    assert!((menu.top_left.y - 78.0).abs() < f32::EPSILON);
    assert!((menu.top_left.x - 451.0).abs() < f32::EPSILON, "{menu:?}");

    press_control(&mut toolbar, PointerKind::Finger, "bold");
    assert_eq!(toolbar.open_menu(), None);
}
