use super::*;
use crate::text::Paragraph;

fn text(lines: &[&str]) -> Text {
    Text::new(Document::new(lines.iter().map(|line| Paragraph::plain(line)).collect()))
}

fn all(text: &Text) -> String {
    text.document.text_in(0..text.document.utf16_len())
}

fn type_keys(text: &mut Text, keys: &str) {
    for key in keys.chars() {
        text.insert(&key.to_string());
    }
}

#[test]
fn a_typing_run_is_one_undo_step_and_redo_restores_it() {
    let mut text = text(&["hello"]);
    text.select(Selection::caret(5));
    type_keys(&mut text, " world");
    assert_eq!(all(&text), "hello world");
    text.undo();
    assert_eq!(all(&text), "hello");
    assert_eq!(text.document.selection, Selection::caret(5));
    text.redo();
    assert_eq!(all(&text), "hello world");
    assert_eq!(text.document.selection, Selection::caret(11));
}

#[test]
fn moving_the_caret_starts_a_new_typing_step() {
    let mut text = text(&["ab"]);
    text.select(Selection::caret(2));
    type_keys(&mut text, "cd");
    text.select(Selection::caret(0));
    type_keys(&mut text, "xy");
    assert_eq!(all(&text), "xyabcd");
    text.undo();
    assert_eq!(all(&text), "abcd");
    text.undo();
    assert_eq!(all(&text), "ab");
}

#[test]
fn an_autocorrection_joins_the_typing_run_it_corrects() {
    let mut text = text(&["x"]);
    text.select(Selection::caret(1));
    type_keys(&mut text, " teh");
    let outcome = text.replace(2..5, "the", EditKind::Replace);
    assert!(!outcome.new_group);
    type_keys(&mut text, " ");
    assert_eq!(all(&text), "x the ");
    text.undo();
    assert_eq!(all(&text), "x");
    assert_eq!(text.document.selection, Selection::caret(1));
}

#[test]
fn a_replacement_outside_a_typing_run_is_its_own_step() {
    let mut text = text(&["one teh"]);
    text.select(Selection::caret(7));
    let outcome = text.replace(4..7, "the", EditKind::Replace);
    assert!(outcome.new_group);
    text.undo();
    assert_eq!(all(&text), "one teh");
}

#[test]
fn typing_that_starts_a_sentence_opens_a_new_step() {
    let mut text = text(&["End."]);
    text.select(Selection::caret(4));
    type_keys(&mut text, " Next word");
    text.undo();
    assert_eq!(all(&text), "End. ");
    text.undo();
    assert_eq!(all(&text), "End.");
}

#[test]
fn the_keyboard_selecting_a_character_before_deleting_it_keeps_the_typing_step() {
    let mut text = text(&["ab"]);
    text.select(Selection::caret(2));
    type_keys(&mut text, "cd");
    text.select(Selection { anchor: 3, focus: 4, upstream: false });
    text.delete_backward();
    type_keys(&mut text, "x");
    assert_eq!(all(&text), "abcx");
    text.undo();
    assert_eq!(all(&text), "ab");
}

#[test]
fn undo_restores_deleted_bold_text() {
    let mut text = Text::new(Document::new(vec![Paragraph::bold("Title"), Paragraph::plain("body")]));
    text.select(Selection::caret(6));
    text.delete_backward();
    assert_eq!(all(&text), "Titlebody");
    text.undo();
    assert_eq!(all(&text), "Title\nbody");
    assert_eq!(text.document.paragraphs()[0].bold, [0..5]);
}

#[test]
fn backspace_deletes_a_whole_emoji_sequence_and_joins_paragraphs() {
    let mut text = text(&["a👨‍👩‍👧‍👦", "🇯🇵👍🏽"]);
    let end = text.document.utf16_len();
    text.select(Selection::caret(end));
    text.delete_backward();
    assert_eq!(all(&text), "a👨‍👩‍👧‍👦\n🇯🇵");
    text.delete_backward();
    assert_eq!(all(&text), "a👨‍👩‍👧‍👦\n");
    text.delete_backward();
    assert_eq!(all(&text), "a👨‍👩‍👧‍👦");
    text.delete_backward();
    assert_eq!(all(&text), "a");
}

#[test]
fn composing_marks_text_then_commits_it_as_one_undo_step() {
    let mut text = text(&["x"]);
    text.select(Selection::caret(1));
    text.set_marked("n", 1..1);
    text.set_marked("に", 1..1);
    text.set_marked("にほ", 2..2);
    assert_eq!(text.document.marked, Some(1..3));
    assert_eq!(text.document.selection, Selection::caret(3));
    text.set_marked("日本", 0..2);
    assert_eq!(text.document.selection.range(), 1..3);
    text.unmark();
    assert_eq!(text.document.marked, None);
    assert_eq!(all(&text), "x日本");
    text.undo();
    assert_eq!(all(&text), "x");
}

#[test]
fn insert_text_replaces_the_marked_text() {
    let mut text = text(&[""]);
    text.set_marked("nihao", 5..5);
    text.insert("你好");
    assert_eq!(all(&text), "你好");
    assert_eq!(text.document.marked, None);
    assert_eq!(text.document.selection, Selection::caret(2));
}

#[test]
fn clearing_the_marked_text_removes_it() {
    let mut text = text(&["ab"]);
    text.select(Selection::caret(2));
    text.set_marked("k", 1..1);
    text.set_marked("", 0..0);
    assert_eq!(all(&text), "ab");
    assert_eq!(text.document.marked, None);
}

#[test]
fn return_splits_the_paragraph_and_backspace_joins_it_again() {
    let mut text = text(&["onetwo"]);
    text.select(Selection::caret(3));
    text.insert("\n");
    assert_eq!(text.document.paragraphs().len(), 2);
    assert_eq!(text.document.selection, Selection::caret(4));
    text.delete_backward();
    assert_eq!(all(&text), "onetwo");
}

fn bold_runs(text: &Text, paragraph: usize) -> Vec<std::ops::Range<usize>> {
    text.document.paragraphs()[paragraph].bold.clone()
}

#[test]
fn bold_over_a_selection_is_one_undo_step_that_keeps_the_selection() {
    let mut text = text(&["one two three", "four"]);
    text.select(Selection { anchor: 4, focus: 17, upstream: false });
    let outcome = text.toggle_bold();
    assert!(outcome.new_group);
    assert_eq!(bold_runs(&text, 0), vec![4..13]);
    assert_eq!(bold_runs(&text, 1), vec![0..3]);
    assert_eq!(text.document.selection, Selection { anchor: 4, focus: 17, upstream: false });
    assert_eq!(all(&text), "one two three\nfour");
    text.undo();
    assert_eq!(bold_runs(&text, 0), Vec::<std::ops::Range<usize>>::new());
    assert_eq!(bold_runs(&text, 1), Vec::<std::ops::Range<usize>>::new());
    text.redo();
    assert_eq!(bold_runs(&text, 0), vec![4..13]);
}

#[test]
fn bold_again_over_an_all_bold_selection_removes_it_and_merges_neighbours() {
    let mut text = text(&["one two three"]);
    text.select(Selection { anchor: 0, focus: 13, upstream: false });
    text.toggle_bold();
    text.select(Selection { anchor: 4, focus: 7, upstream: false });
    text.toggle_bold();
    assert_eq!(bold_runs(&text, 0), vec![0..4, 7..13]);
    text.select(Selection { anchor: 2, focus: 9, upstream: false });
    text.toggle_bold();
    assert_eq!(bold_runs(&text, 0), vec![0..13]);
    text.toggle_bold();
    assert_eq!(bold_runs(&text, 0), vec![0..2, 9..13]);
}

#[test]
fn bold_at_a_caret_makes_the_next_typing_bold_until_the_caret_moves() {
    let mut text = text(&["ab"]);
    text.select(Selection::caret(1));
    text.toggle_bold();
    assert!(text.document.is_bold(1..1));
    type_keys(&mut text, "XY");
    assert_eq!(all(&text), "aXYb");
    assert_eq!(bold_runs(&text, 0), vec![1..3]);
    text.select(Selection::caret(0));
    type_keys(&mut text, "z");
    assert_eq!(bold_runs(&text, 0), vec![2..4]);
}

#[test]
fn a_paste_inside_a_typing_run_is_its_own_undo_step() {
    let mut text = text(&["ab"]);
    text.select(Selection::caret(2));
    type_keys(&mut text, "cd");
    let outcome = text.replace(4..4, "PASTED", EditKind::Other);
    assert!(outcome.new_group);
    type_keys(&mut text, "e");
    assert_eq!(all(&text), "abcdPASTEDe");
    text.undo();
    assert_eq!(all(&text), "abcdPASTED");
    text.undo();
    assert_eq!(all(&text), "abcd");
}
