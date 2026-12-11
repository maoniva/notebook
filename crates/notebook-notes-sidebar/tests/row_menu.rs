use geometry::Point;
use notebook_model::{Id, NoteId, NotebookId, NotebookSummary};
use notebook_notes_sidebar::{NoteListAsk, NoteRowMenu, NoteRowMenuItem, NoteRowMenuOffers};

const NOTE: NoteId = NoteId::new(Id::from_bytes([1; 16]));

fn notebook_id(place: u32) -> NotebookId {
    let mut bytes = [0; 16];
    bytes[12..].copy_from_slice(&place.to_be_bytes());
    NotebookId::new(Id::from_bytes(bytes))
}

fn menu_with_other_notebooks(count: u32) -> NoteRowMenu {
    NoteRowMenu {
        row: 7,
        note: NOTE,
        label: "Groceries".to_owned(),
        offers: NoteRowMenuOffers::Note {
            other_notebooks: (0..count)
                .map(|place| NotebookSummary {
                    id: notebook_id(place),
                    name: format!("Notebook {place}"),
                    note_count: 1,
                })
                .collect(),
        },
        at: Point::new(10.0, 10.0),
    }
}

#[test]
fn move_and_copy_go_to_the_notebook_chosen_with_more_than_a_thousand_other_notebooks() {
    let menu = menu_with_other_notebooks(1_001);
    assert_eq!(
        menu.ask_of(NoteRowMenuItem::MoveTo(1_000)),
        Some(NoteListAsk::Move {
            note: NOTE,
            to: notebook_id(1_000)
        })
    );
    assert_eq!(
        menu.ask_of(NoteRowMenuItem::CopyTo(1_000)),
        Some(NoteListAsk::Copy {
            note: NOTE,
            to: notebook_id(1_000)
        })
    );
}

#[test]
fn an_item_naming_a_notebook_beyond_the_others_asks_nothing() {
    let menu = menu_with_other_notebooks(2);
    assert_eq!(menu.ask_of(NoteRowMenuItem::MoveTo(2)), None);
}
