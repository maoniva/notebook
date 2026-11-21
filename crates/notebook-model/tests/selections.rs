use notebook_model::{Affinity, BlockId, Id, Selection, TextOffset, TextPosition, Time};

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
    let caret = Selection::caret(at);
    assert_eq!(caret.anchor, at);
    assert_eq!(caret.head, at);
    assert!(caret.is_caret());
    assert_eq!(caret.caret_position(), Some(at));
}

#[test]
fn a_selection_whose_head_is_elsewhere_is_not_a_caret() {
    let anchor = position(block(1), "Eggs", 3);
    let head = position(block(1), "Eggs", 1);
    let selection = Selection { anchor, head };
    assert!(!selection.is_caret());
    assert_eq!(selection.caret_position(), None);
}

#[test]
fn a_selection_can_end_in_another_block() {
    let anchor = position(block(1), "Eggs", 4);
    let head = position(block(2), "Milk", 0);
    let selection = Selection { anchor, head };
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
    let selection = Selection { anchor, head };
    assert!(selection.is_caret());
    assert_eq!(selection.caret_position(), Some(head));
}
