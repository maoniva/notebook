use interface_kit::ControlId;
use notebook_info_sidebar::is_note_actions_button;

#[test]
fn only_the_note_actions_part_of_a_note_header_is_a_note_actions_button() {
    let ids = [
        ControlId::new("note header", 3),
        ControlId::new("note header", 7),
        ControlId::new("note header", 4),
        ControlId::new("note header", 5),
        ControlId::new("info sidebar button", 3),
    ];

    let note_actions: Vec<bool> = ids.into_iter().map(is_note_actions_button).collect();

    assert_eq!(note_actions, vec![true, true, false, false, false]);
}
