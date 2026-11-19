use super::*;
use crate::editing::Text;
use crate::history::EditKind;
use crate::text::Paragraph;

fn text(paragraphs: &[&str]) -> Text {
    Text::new(Document::new(paragraphs.iter().map(|text| Paragraph::plain(text)).collect()))
}

fn edit(text: &mut Text, spelling: &mut Spelling, range: Range<usize>, with: &str) {
    let outcome = text.replace(range, with, EditKind::Other);
    for splice in outcome.splices {
        spelling.splice(splice, &text.document);
    }
}

fn words<'a>(text: &'a Text, spelling: &Spelling, paragraph: usize) -> Vec<&'a str> {
    let source = &text.document.paragraphs()[paragraph].text;
    spelling.ranges(paragraph).iter().map(|range| &source[range.clone()]).collect()
}

#[test]
fn utf16_ranges_become_byte_ranges() {
    assert_eq!(utf16_to_bytes("a😀 teh", 4..7), Some(6..9));
    assert_eq!(utf16_to_bytes("café wrold", 5..10), Some(6..11));
    assert_eq!(utf16_to_bytes("abc", 2..9), None);
}

#[test]
fn checked_ranges_are_fresh_until_an_edit() {
    let text = text(&["the wrold is teh same"]);
    let mut spelling = Spelling::new(1);
    assert!(!spelling.is_fresh(0));
    assert!(spelling.set(0, &text.document.paragraphs()[0].text, &[4..9, 13..16]));
    assert!(spelling.is_fresh(0));
    assert_eq!(words(&text, &spelling, 0), vec!["wrold", "teh"]);
    assert!(!spelling.set(0, &text.document.paragraphs()[0].text, &[4..9, 13..16]));
}

#[test]
fn an_edit_before_a_word_shifts_it_and_an_edit_inside_drops_it() {
    let mut text = text(&["one wrold and teh end"]);
    let mut spelling = Spelling::new(1);
    spelling.set(0, "one wrold and teh end", &[4..9, 14..17]);
    edit(&mut text, &mut spelling, 0..3, "a single");
    assert_eq!(text.document.paragraphs()[0].text, "a single wrold and teh end");
    assert_eq!(words(&text, &spelling, 0), vec!["wrold", "teh"]);
    assert!(!spelling.is_fresh(0));
    edit(&mut text, &mut spelling, 11..11, "o");
    assert_eq!(text.document.paragraphs()[0].text, "a single wroold and teh end");
    assert_eq!(words(&text, &spelling, 0), vec!["teh"]);
    edit(&mut text, &mut spelling, 27..27, "!");
    assert_eq!(words(&text, &spelling, 0), vec!["teh"]);
}

#[test]
fn return_splits_ranges_between_the_two_paragraphs() {
    let mut text = text(&["first", "teh middle wrold", "last"]);
    let mut spelling = Spelling::new(3);
    spelling.set(1, "teh middle wrold", &[0..3, 11..16]);
    edit(&mut text, &mut spelling, 10..10, "\n");
    assert_eq!(text.document.paragraphs()[1].text, "teh ");
    assert_eq!(text.document.paragraphs()[2].text, "middle wrold");
    assert_eq!(words(&text, &spelling, 1), vec!["teh"]);
    assert_eq!(words(&text, &spelling, 2), vec!["wrold"]);
    assert_eq!(words(&text, &spelling, 3), Vec::<&str>::new());
}

#[test]
fn joining_paragraphs_keeps_both_sides() {
    let mut text = text(&["teh one", "two wrold"]);
    let mut spelling = Spelling::new(2);
    spelling.set(0, "teh one", &[0..3]);
    spelling.set(1, "two wrold", &[4..9]);
    edit(&mut text, &mut spelling, 7..8, " ");
    assert_eq!(text.document.paragraphs()[0].text, "teh one two wrold");
    assert_eq!(words(&text, &spelling, 0), vec!["teh", "wrold"]);
}

#[test]
fn unchecked_paragraphs_stay_unchecked_and_later_ones_move() {
    let mut text = text(&["a", "b", "teh"]);
    let mut spelling = Spelling::new(3);
    spelling.set(2, "teh", &[0..3]);
    edit(&mut text, &mut spelling, 0..1, "x\ny");
    assert!(spelling.entry(0).is_some_and(|entry| entry.checked.is_none()));
    assert_eq!(words(&text, &spelling, 3), vec!["teh"]);
    assert!(spelling.is_fresh(3));
}
