use notebook_editor::{
    Action, Ask, BlockInNote, ChromeLevel, ChromeRegion, ChromeRegionSight, DatesRead,
    InterfaceModel, NamedAction, OpenSidebars, ReadFirst, SearchHitPlace, Sidebar,
    SidebarArrangement, ToolbarShowing,
};

use notebook_model::{NoteOrder, TextSelection};

use crate::interface_model::{FixedNotebook, apply, at, block_id, note_id};

const NOTES_ONLY: OpenSidebars = OpenSidebars {
    notes: true,
    info: false,
};

const INFO_ONLY: OpenSidebars = OpenSidebars {
    notes: false,
    info: true,
};

fn on_the_strip(open: OpenSidebars) -> InterfaceModel {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new().with_sidebar_arrangement(SidebarArrangement::Strip);
    model
        .apply(Action::SettleSidebars(open), &mut notebook)
        .expect("settling the sidebars reads nothing");
    model
}

#[test]
fn the_notes_sidebar_is_open_at_a_first_launch_and_its_action_closes_and_opens_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new();
    let mut open = vec![model.open_sidebars()];
    for _ in 0..2 {
        let applied = apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Notes),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        assert!(applied.taken);
        open.push(model.open_sidebars());
    }
    let notes_only = OpenSidebars {
        notes: true,
        info: false,
    };
    assert_eq!(open, [notes_only, OpenSidebars::default(), notes_only]);
}

#[test]
fn the_sidebars_a_device_kept_replace_those_of_a_first_launch() {
    let kept = OpenSidebars {
        notes: false,
        info: true,
    };
    let model = InterfaceModel::new().with_open_sidebars(kept);
    assert_eq!(model.open_sidebars(), kept);
}

#[test]
fn the_info_sidebar_s_action_opens_it_beside_the_notes_sidebar_and_closes_it() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new();
    let mut open = Vec::new();
    for _ in 0..2 {
        apply(
            &mut model,
            NamedAction::ToggleSidebar(Sidebar::Info),
            &mut notebook,
        )
        .expect("a sidebar reads nothing");
        open.push(model.open_sidebars());
    }
    let both = OpenSidebars {
        notes: true,
        info: true,
    };
    assert_eq!(open, [both, OpenSidebars::AT_FIRST_LAUNCH]);
}

#[test]
fn dates_read_in_full_until_their_action_switches_them_to_relative_and_back() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new();
    let mut read = vec![model.dates_read()];
    for _ in 0..2 {
        let applied = apply(&mut model, NamedAction::ToggleRelativeDates, &mut notebook)
            .expect("dates read nothing");
        assert!(applied.taken);
        read.push(model.dates_read());
    }
    assert_eq!(
        read,
        [DatesRead::Full, DatesRead::Relative, DatesRead::Full]
    );
}

#[test]
fn how_dates_read_on_a_device_replaces_the_full_dates_of_a_first_launch() {
    let model = InterfaceModel::new().with_dates_read(DatesRead::Relative);
    assert_eq!(model.dates_read(), DatesRead::Relative);
}

#[test]
fn going_to_the_strip_closes_both_sidebars() {
    let model = on_the_strip(OpenSidebars::default());
    assert_eq!(model.sidebar_arrangement(), SidebarArrangement::Strip);
    assert_eq!(model.open_sidebars(), OpenSidebars::default());
}

#[test]
fn a_settled_pan_leaves_open_the_sidebars_it_settled_on() {
    assert_eq!(on_the_strip(INFO_ONLY).open_sidebars(), INFO_ONLY);
}

#[test]
fn on_the_strip_opening_one_sidebar_closes_the_other() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = on_the_strip(NOTES_ONLY);
    apply(
        &mut model,
        NamedAction::ToggleSidebar(Sidebar::Info),
        &mut notebook,
    )
    .expect("a sidebar reads nothing");
    assert_eq!(model.open_sidebars(), INFO_ONLY);
}

#[test]
fn on_the_strip_going_to_a_note_closes_the_notes_sidebar_and_raises_the_keyboard_only_for_a_blank_note()
 {
    let mut notebook = FixedNotebook::of(&[(1, "Written"), (2, "")]);
    let mut asked_for_keyboard = Vec::new();
    for note in [1, 2] {
        let mut model = on_the_strip(NOTES_ONLY);
        let applied = model
            .apply(Action::GoToNote(note_id(note)), &mut notebook)
            .expect("the note's start is loaded");
        assert_eq!(model.open_sidebars(), OpenSidebars::default());
        asked_for_keyboard.push(applied.asks.contains(&Ask::RaiseKeyboard));
    }
    assert_eq!(asked_for_keyboard, [false, true]);
}

fn search_hit_place(
    (note, order): (u8, u64),
    block: u8,
    text: &str,
    bytes: (usize, usize),
) -> SearchHitPlace {
    SearchHitPlace {
        block: BlockInNote {
            note: note_id(note),
            order,
        },
        block_id: block_id(block),
        found_word: at(block, text, bytes.0).text_offset..at(block, text, bytes.1).text_offset,
    }
}

#[test]
fn on_the_strip_opening_a_search_hit_selects_it_shows_it_and_closes_the_notes_sidebar() {
    let mut notebook = FixedNotebook::of(&[(1, "Trip"), (1, "Book the ferry")]);
    let mut model = on_the_strip(NOTES_ONLY);
    let found = search_hit_place((1, 1), 2, "Book the ferry", (9, 14));
    let applied = model
        .apply(Action::OpenSearchHit(found.clone()), &mut notebook)
        .expect("the found word's block is loaded");
    assert_eq!(
        model.text_selection(),
        Some(TextSelection {
            anchor: at(2, "Book the ferry", 9),
            head: at(2, "Book the ferry", 14),
        })
    );
    assert!(applied.asks.contains(&Ask::ShowSearchHit {
        block: block_id(2),
        found_word: found.found_word,
    }));
    assert_eq!(model.open_sidebars(), OpenSidebars::default());
}

#[test]
fn opening_a_search_hit_whose_block_is_not_loaded_reads_around_it_first() {
    let mut notebook = FixedNotebook::of(&[(1, "Trip")]);
    let mut model = InterfaceModel::new();
    let found = search_hit_place((1, 4), 9, "Book the ferry", (9, 14));
    assert_eq!(
        model.apply(Action::OpenSearchHit(found), &mut notebook),
        Err(ReadFirst::AroundBlock(BlockInNote {
            note: note_id(1),
            order: 4,
        }))
    );
}

#[test]
fn beside_the_notebook_view_going_to_a_note_leaves_the_sidebars_open() {
    let mut notebook = FixedNotebook::of(&[(1, "")]);
    let mut model = InterfaceModel::new();
    let applied = model
        .apply(Action::GoToNote(note_id(1)), &mut notebook)
        .expect("the note's start is loaded");
    assert_eq!(model.open_sidebars(), NOTES_ONLY);
    assert!(!applied.asks.contains(&Ask::RaiseKeyboard));
}

#[test]
fn on_the_strip_a_new_note_goes_to_the_notebook_view() {
    let mut notebook = FixedNotebook::of(&[(1, "Written")]);
    let mut model = on_the_strip(INFO_ONLY);
    apply(&mut model, NamedAction::NewNote, &mut notebook).expect("the notebook's end is loaded");
    assert_eq!(model.open_sidebars(), OpenSidebars::default());
}

#[test]
fn a_selection_owns_the_drag_while_the_platform_drags_it_until_the_drag_ends() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = on_the_strip(OpenSidebars::default());
    let mut owns = vec![model.selection_owns_the_drag()];
    for action in [
        Action::StartPlatformSelectionDrag,
        Action::EndPlatformSelectionDrag,
        Action::StartKeyboardCaretFloat,
    ] {
        model
            .apply(action, &mut notebook)
            .expect("a drag reads nothing");
        owns.push(model.selection_owns_the_drag());
    }
    assert_eq!(owns, [false, true, false, true]);
}

#[test]
fn on_the_strip_a_sidebar_that_opens_hides_the_toolbar() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = on_the_strip(OpenSidebars::default());
    model
        .apply(Action::ShowToolbar, &mut notebook)
        .expect("the toolbar reads nothing");
    model
        .apply(Action::SettleSidebars(INFO_ONLY), &mut notebook)
        .expect("settling the sidebars reads nothing");
    assert_eq!(model.toolbar(), ToolbarShowing::Hidden);
}

#[test]
fn notes_are_in_written_order_until_an_order_is_chosen_and_each_choice_sets_its_order() {
    let mut notebook = FixedNotebook::of(&[]);
    let mut model = InterfaceModel::new();
    let mut orders = vec![model.note_order()];
    for order in [NoteOrder::Modified, NoteOrder::Created, NoteOrder::Written] {
        let applied = apply(&mut model, NamedAction::SetNoteOrder(order), &mut notebook)
            .expect("an order reads nothing");
        assert!(applied.taken);
        orders.push(model.note_order());
    }
    assert_eq!(
        orders,
        [
            NoteOrder::Written,
            NoteOrder::Modified,
            NoteOrder::Created,
            NoteOrder::Written
        ]
    );
}

#[test]
fn the_note_order_a_device_kept_replaces_the_written_order_of_a_first_launch() {
    let model = InterfaceModel::new().with_note_order(NoteOrder::Created);
    assert_eq!(model.note_order(), NoteOrder::Created);
}

#[test]
fn the_window_chrome_is_full_where_it_does_not_show_and_a_sidebar_s_button_follows_the_rules_there()
{
    let mut model = InterfaceModel::new();
    model
        .apply(Action::RestChrome, &mut FixedNotebook::of(&[]))
        .expect("resting the chrome reads nothing");
    let chrome = model.chrome();
    for region in [ChromeRegion::WindowButtons, ChromeRegion::WindowEdge] {
        assert_eq!(
            chrome.level(region, ChromeRegionSight::Unseen),
            ChromeLevel::Full
        );
    }
    assert_eq!(
        chrome.level(ChromeRegion::WindowButtons, ChromeRegionSight::UnderPointer),
        ChromeLevel::Resting
    );
    assert_eq!(
        chrome.level(ChromeRegion::WindowEdge, ChromeRegionSight::Seen),
        ChromeLevel::Full
    );
    assert_eq!(
        chrome.level(
            ChromeRegion::SidebarButton(Sidebar::Notes),
            ChromeRegionSight::Unseen
        ),
        ChromeLevel::Resting
    );
}
