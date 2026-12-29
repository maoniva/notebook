use notebook_model::{
    Affinity, BlockId, Id, Selection, SelectionEnd, TextOffset, TextPosition, TextSelection, Time,
};

fn block(random: u8) -> BlockId {
    BlockId::new(Id::new(
        Time::from_unix_millis(1_700_000_000_000),
        [random; 10],
    ))
}

fn position(block: BlockId, text: &str, byte: usize) -> TextPosition {
    TextPosition::new(
        block,
        TextOffset::new(text, byte).expect("a character boundary"),
    )
}

#[test]
fn a_text_offset_at_the_start_or_end_of_a_text_is_on_its_ends() {
    assert_eq!(TextOffset::START.get(), 0);
    assert_eq!(TextOffset::end_of("café").get(), 5);
    assert_eq!(TextOffset::end_of("").get(), 0);
}

#[test]
fn a_caret_is_a_selection_whose_anchor_and_head_are_one_text_position() {
    let at = position(block(1), "Eggs", 2);
    let caret = TextSelection::caret(at);
    assert_eq!(caret.anchor, at);
    assert_eq!(caret.head, at);
    assert!(caret.is_caret());
    assert_eq!(caret.caret_position(), Some(at));
}

#[test]
fn a_selection_whose_head_is_elsewhere_is_not_a_caret() {
    let anchor = position(block(1), "Eggs", 3);
    let head = position(block(1), "Eggs", 1);
    let selection = TextSelection { anchor, head };
    assert!(!selection.is_caret());
    assert_eq!(selection.caret_position(), None);
}

#[test]
fn a_selection_can_end_in_another_block() {
    let anchor = position(block(1), "Eggs", 4);
    let head = position(block(2), "Milk", 0);
    let selection = TextSelection { anchor, head };
    assert!(!selection.is_caret());
    assert_eq!(selection.head.block, block(2));
}

#[test]
fn a_selection_between_the_two_sides_of_one_text_offset_is_a_caret_at_its_head() {
    let anchor = position(block(1), "Eggs", 2);
    let head = TextPosition {
        affinity: Affinity::Before,
        ..anchor
    };
    let selection = TextSelection { anchor, head };
    assert!(selection.is_caret());
    assert_eq!(selection.caret_position(), Some(head));
}

fn place_in_two_notes(asked: BlockId) -> Option<usize> {
    [block(1), block(2), block(3)]
        .iter()
        .position(|&placed| placed == asked)
}

#[test]
fn the_start_of_a_note_date_lies_between_the_note_before_and_its_own_note() {
    let end_of_the_note_before = SelectionEnd::Text(position(block(1), "Milk", 4));
    let note_date_start = SelectionEnd::NoteDateStart(block(2));
    let start_of_its_note = SelectionEnd::Text(position(block(2), "Eggs", 0));
    assert!(end_of_the_note_before.comes_before(note_date_start, place_in_two_notes));
    assert!(note_date_start.comes_before(start_of_its_note, place_in_two_notes));
    assert!(!start_of_its_note.comes_before(note_date_start, place_in_two_notes));
    assert_eq!(
        note_date_start.text_position(),
        position(block(2), "Eggs", 0)
    );
}

#[test]
fn a_selection_of_a_note_date_alone_holds_no_text_and_is_no_caret() {
    let note_date = Selection::of_note_date(block(2));
    assert!(note_date.holds_a_note_date_alone());
    assert!(!note_date.is_caret());
    assert!(note_date.text().is_caret());
    assert!(note_date.holds_note_date_above(block(2), place_in_two_notes));
    assert!(!note_date.holds_note_date_above(block(1), place_in_two_notes));
}

#[test]
fn a_selection_backwards_from_one_note_into_the_one_before_holds_the_note_date_between() {
    let selection = Selection::of_text(TextSelection {
        anchor: position(block(2), "Eggs", 0),
        head: position(block(1), "Milk", 4),
    });
    assert!(selection.holds_note_date_above(block(2), place_in_two_notes));
    assert!(!selection.holds_note_date_above(block(1), place_in_two_notes));
}

#[test]
fn a_reversed_selection_has_its_anchor_and_head_the_other_way_round() {
    let start = position(block(1), "Eggs", 1);
    let end = position(block(1), "Eggs", 3);
    let forward = TextSelection {
        anchor: start,
        head: end,
    };
    let backward = TextSelection {
        anchor: end,
        head: start,
    };
    assert_eq!(forward.reversed(), backward);
    assert_eq!(
        Selection::of_text(forward).reversed(),
        Selection::of_text(backward)
    );
}
