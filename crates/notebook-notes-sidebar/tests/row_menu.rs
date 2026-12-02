use std::time::Duration;

use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostTime, Key, KeyEvent, KeyState, Modifiers, NamedKey,
};
use interface_kit::Theme;
use notebook_model::{Id, NoteId, NotebookId};
use notebook_notes_sidebar::{NoteListAsk, NoteRowMenu, NoteRowMenuOffers, NoteRowMenuOpening};
use notebook_store::NotebookSummary;
use text_layout::Fonts;

const NOTE: NoteId = NoteId::new(Id::from_bytes([1; 16]));

fn notebook_id(place: u32) -> NotebookId {
    let mut bytes = [0; 16];
    bytes[12..].copy_from_slice(&place.to_be_bytes());
    NotebookId::new(Id::from_bytes(bytes))
}

fn other_notebooks(count: u32) -> Vec<NotebookSummary> {
    (0..count)
        .map(|place| NotebookSummary {
            id: notebook_id(place),
            name: format!("Notebook {place}"),
            note_count: 1,
        })
        .collect()
}

fn press(menu: &mut NoteRowMenu, key: NamedKey) -> Option<NoteListAsk> {
    menu.handle_event(&HostEvent {
        time: HostTime(Duration::from_millis(10)),
        kind: HostEventKind::Key(KeyEvent {
            key: Key::Named(key),
            state: KeyState::Pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
            text: None,
        }),
    })
    .and_then(|response| response.ask)
}

fn choose_last_notebook(submenu_place: usize, others: &[NotebookSummary]) -> Option<NoteListAsk> {
    let opening = NoteRowMenuOpening {
        note: NOTE,
        label: "Groceries",
        offers: NoteRowMenuOffers::Note {
            other_notebooks: others,
        },
        at: Point::new(10.0, 10.0),
        within: Rect::new(Point::new(0.0, 0.0), Size::new(1200.0, 800.0)),
        theme: Theme::LIGHT,
        time: HostTime(Duration::ZERO),
    };
    let mut menu = NoteRowMenu::open(opening, &mut Fonts::bundled());
    for _ in 0..=submenu_place {
        press(&mut menu, NamedKey::ArrowDown);
    }
    press(&mut menu, NamedKey::ArrowRight);
    press(&mut menu, NamedKey::End);
    press(&mut menu, NamedKey::Enter)
}

#[test]
fn move_and_copy_go_to_the_notebook_chosen_with_more_than_a_thousand_other_notebooks() {
    let others = other_notebooks(1_001);
    assert_eq!(
        choose_last_notebook(0, &others),
        Some(NoteListAsk::Move {
            note: NOTE,
            to: notebook_id(1_000)
        })
    );
    assert_eq!(
        choose_last_notebook(1, &others),
        Some(NoteListAsk::Copy {
            note: NOTE,
            to: notebook_id(1_000)
        })
    );
}
