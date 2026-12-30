use host_contract::{ModifierKey, Modifiers};
use host_macos::FieldEditing;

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
