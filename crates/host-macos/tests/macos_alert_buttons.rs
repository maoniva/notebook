use host_contract::{AlertButton, AlertButtonKind, ModifierKey, Modifiers};
use host_macos::{AlertButtonKey, AlertButtonsPlaced, FieldEditing, PlacedAlertButton};

fn button(label: &str, kind: AlertButtonKind) -> AlertButton {
    AlertButton {
        label: label.to_owned(),
        kind,
    }
}

fn a_deletion() -> AlertButtonsPlaced {
    AlertButtonsPlaced::of(&[
        button("Cancel", AlertButtonKind::Cancel),
        button("Delete", AlertButtonKind::Destructive),
    ])
}

fn a_name_asked_for() -> AlertButtonsPlaced {
    AlertButtonsPlaced::of(&[
        button("Cancel", AlertButtonKind::Cancel),
        button("Create", AlertButtonKind::Default),
    ])
}

#[test]
fn escape_cancels_and_no_key_presses_a_deletion() {
    assert_eq!(
        a_deletion().from_the_trailing_side(),
        [
            PlacedAlertButton {
                place_in_alert: 1,
                key: AlertButtonKey::None,
                looks_destructive: true,
            },
            PlacedAlertButton {
                place_in_alert: 0,
                key: AlertButtonKey::Escape,
                looks_destructive: false,
            },
        ]
    );
}

#[test]
fn return_presses_the_default_button() {
    assert_eq!(
        a_name_asked_for().from_the_trailing_side(),
        [
            PlacedAlertButton {
                place_in_alert: 1,
                key: AlertButtonKey::Return,
                looks_destructive: false,
            },
            PlacedAlertButton {
                place_in_alert: 0,
                key: AlertButtonKey::Escape,
                looks_destructive: false,
            },
        ]
    );
}

#[test]
fn cancel_comes_last_wherever_the_app_put_it() {
    let placed = AlertButtonsPlaced::of(&[
        button("Keep Both", AlertButtonKind::Default),
        button("Cancel", AlertButtonKind::Cancel),
        button("Replace", AlertButtonKind::Destructive),
    ]);

    let from_the_trailing_side: Vec<usize> = (placed.from_the_trailing_side().iter())
        .map(|button| button.place_in_alert)
        .collect();

    assert_eq!(from_the_trailing_side, [2, 0, 1]);
}

#[test]
fn appkit_s_answer_names_the_button_pressed_by_its_place_in_the_app_s_alert() {
    const FIRST_BUTTON: isize = 1000;
    const SECOND_BUTTON: isize = 1001;
    const SHEET_ENDED_BY_THE_HOST: isize = -1000;
    let placed = a_deletion();

    assert_eq!(placed.place_pressed(FIRST_BUTTON), Some(1));
    assert_eq!(placed.place_pressed(SECOND_BUTTON), Some(0));
    assert_eq!(placed.place_pressed(1002), None);
    assert_eq!(placed.place_pressed(SHEET_ENDED_BY_THE_HOST), None);
}

#[test]
fn the_menu_bar_s_editing_keys_act_on_an_alert_s_field_and_no_other_does() {
    let command = Modifiers::NONE.with(ModifierKey::Command);
    let with_shift = command.with(ModifierKey::Shift);
    let with_alt = command.with(ModifierKey::Alt);

    for (key, modifiers, editing) in [
        ("x", command, Some(FieldEditing::Cut)),
        ("c", command, Some(FieldEditing::Copy)),
        ("v", command, Some(FieldEditing::Paste)),
        ("a", command, Some(FieldEditing::SelectAll)),
        ("z", command, Some(FieldEditing::Undo)),
        ("Z", with_shift, Some(FieldEditing::Redo)),
        ("n", command, None),
        ("V", with_shift, None),
        ("c", with_alt, None),
        ("", command, None),
    ] {
        assert_eq!(
            FieldEditing::of_key(key, modifiers),
            editing,
            "{key} {modifiers:?}"
        );
    }
}
