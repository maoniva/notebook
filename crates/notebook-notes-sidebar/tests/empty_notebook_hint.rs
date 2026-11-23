use geometry::{Point, Rect, Size};
use host_contract::{KeyConventions, PointerKind};
use interface_kit::{ControlDescriptions, ControlId, Role, Theme};
use notebook_model::{NoteOrder, Time};
use notebook_notes_sidebar::{NoteList, NoteListBands, NoteListPlace, NoteListRows};
use text_layout::Fonts;

fn words_of_an_empty_notebook(
    key_conventions: KeyConventions,
    pointer: PointerKind,
) -> Vec<String> {
    let mut fonts = Fonts::bundled();
    let mut note_list = NoteList::new(Theme::LIGHT.for_pointer(pointer), key_conventions, pointer);
    let content = Rect::new(Point::new(0.0, 0.0), Size::new(250.0, 600.0));
    note_list.place(
        NoteListPlace {
            content,
            shown: content,
            sync_status_band: 0.0,
            bands: NoteListBands::Beside,
        },
        0,
    );
    note_list.give_rows(
        (NoteListRows::Notes(&[]), NoteOrder::Written),
        Time::from_unix_millis(0),
        &mut fonts,
    );
    let mut descriptions = ControlDescriptions::default();
    note_list.describe(ControlId::new("notes sidebar", 0), &mut descriptions);
    descriptions
        .as_slice()
        .iter()
        .filter(|description| description.role == Role::Text)
        .map(|description| description.label.clone())
        .collect()
}

#[test]
fn an_empty_notebook_names_the_key_for_a_new_note_with_a_mouse_and_the_plus_with_a_finger() {
    assert_eq!(
        [
            words_of_an_empty_notebook(KeyConventions::CommandKey, PointerKind::Mouse),
            words_of_an_empty_notebook(KeyConventions::ControlKey, PointerKind::Mouse),
            words_of_an_empty_notebook(KeyConventions::CommandKey, PointerKind::Finger),
        ],
        [
            vec!["No Notes".to_owned(), "Press ⌘N to create one".to_owned()],
            vec![
                "No Notes".to_owned(),
                "Press Ctrl+N to create one".to_owned()
            ],
            vec![
                "No Notes".to_owned(),
                "Swipe right and tap + to create one".to_owned()
            ],
        ]
    );
}
