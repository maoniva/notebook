use std::time::Duration;

use super::*;
use crate::editing::Text;
use crate::layout::Style;
use crate::text::{Paragraph, Selection};

struct Fixture {
    text: Text,
    flow: Flow,
    typesetter: Typesetter,
}

impl Fixture {
    fn new(lines: &[&str]) -> Self {
        let document = Document::new(lines.iter().map(|line| Paragraph::plain(line)).collect());
        let style = Style::notes(3.0, 375.0, 20.0);
        let mut typesetter = Typesetter::new(style);
        let mut flow = Flow::new(&document, &style);
        flow.measure_for(&document, &mut typesetter, Duration::from_secs(5));
        Self {
            text: Text::new(document),
            flow,
            typesetter,
        }
    }

    fn geometry(&mut self) -> Geometry<'_> {
        Geometry {
            document: &self.text.document,
            flow: &mut self.flow,
            typesetter: &mut self.typesetter,
        }
    }

    fn apply(&mut self, outcome: crate::editing::Outcome) {
        for splice in outcome.splices {
            self.flow.splice(splice, &self.text.document, &mut self.typesetter);
        }
    }
}

const LONG: &str = "The quick brown fox jumps over the lazy dog and keeps running across the field until the sun goes down.";

fn caret(offset: usize) -> Caret {
    Caret { offset, upstream: false }
}

#[test]
fn the_first_caret_sits_at_the_text_origin_one_line_high() {
    let mut fixture = Fixture::new(&["hello", "world"]);
    let rect = fixture.geometry().caret_rect(caret(0));
    assert!((rect.x - 20.0).abs() < 0.5, "{rect:?}");
    assert!((rect.y - 8.0).abs() < 0.5, "{rect:?}");
    assert!((rect.height - 22.0).abs() < 0.5, "{rect:?}");
    let second = fixture.geometry().caret_rect(caret(6));
    assert!((second.y - 30.0).abs() < 0.5, "{second:?}");
}

#[test]
fn the_closest_offset_to_a_caret_is_that_caret() {
    let mut fixture = Fixture::new(&[LONG, "", "second paragraph"]);
    for offset in [0, 1, 17, 50, 90, 104, 105, 106, 113] {
        let rect = fixture.geometry().caret_rect(caret(offset));
        let found = fixture.geometry().closest(rect.x + 0.5, rect.y + rect.height / 2.0);
        assert_eq!(found.offset, offset, "{rect:?}");
    }
}

#[test]
fn moving_down_and_back_up_keeps_the_column() {
    let mut fixture = Fixture::new(&[LONG, "short", LONG]);
    let start = caret(40);
    let (down, goal) = fixture.geometry().moved(start, Direction::Down, None);
    assert!(down.offset > 40);
    let (back, _) = fixture.geometry().moved(down, Direction::Up, Some(goal));
    assert_eq!(back.offset, 40);
    let (top, _) = fixture.geometry().moved(caret(3), Direction::Up, None);
    assert_eq!(top.offset, 0);
}

#[test]
fn moving_right_at_a_paragraph_end_enters_the_next_paragraph() {
    let mut fixture = Fixture::new(&["ab", "cd"]);
    let (next, _) = fixture.geometry().moved(caret(2), Direction::Right, None);
    assert_eq!(next.offset, 3);
    let (back, _) = fixture.geometry().moved(caret(3), Direction::Left, None);
    assert_eq!(back.offset, 2);
}

#[test]
fn a_wrapped_paragraph_has_one_line_range_per_visual_line() {
    let mut fixture = Fixture::new(&[LONG]);
    let first = fixture.geometry().line_bounds(caret(5));
    assert_eq!(first.start, 0);
    assert!(first.end > 20 && first.end < LONG.len(), "{first:?}");
    let second = fixture.geometry().line_bounds(caret(first.end + 1));
    assert_eq!(second.start, first.end);
}

#[test]
fn selection_rects_cover_each_line_and_mark_the_ends() {
    let mut fixture = Fixture::new(&[LONG, "second"]);
    let rects = fixture.geometry().selection_rects(10..110);
    assert!(rects.len() >= 3, "{rects:?}");
    assert!(rects[0].contains_start && !rects[0].contains_end);
    assert!(rects.last().is_some_and(|rect| rect.contains_end));
    assert!(rects.windows(2).all(|pair| pair[0].rect.y <= pair[1].rect.y));
}

#[test]
fn spliced_heights_match_a_fresh_measurement() {
    let mut fixture = Fixture::new(&[LONG, "a", "b", LONG, "c"]);
    fixture.text.select(Selection::caret(3));
    let outcome = fixture.text.insert("\nnew line\n");
    fixture.apply(outcome);
    let outcome = fixture.text.replace(110..130, LONG, crate::history::EditKind::Replace);
    fixture.apply(outcome);
    let document = &fixture.text.document;
    let mut fresh = Flow::new(document, &fixture.typesetter.style);
    fresh.measure_for(document, &mut fixture.typesetter, Duration::from_secs(5));
    assert_eq!(fixture.flow.content_height(), fresh.content_height());
    for index in 0..document.paragraphs().len() {
        assert_eq!(fixture.flow.top(index), fresh.top(index), "{index}");
    }
}

const HEBREW: &str = "עברית: שלום עולם, זהו משפט לבדיקת כיווניות עם English באמצע.";

fn span(text: &str, needle: &str) -> std::ops::Range<usize> {
    let byte = text.find(needle).expect("needle");
    let start = text[..byte].encode_utf16().count();
    start..start + needle.encode_utf16().count()
}

#[test]
fn an_english_word_in_a_hebrew_paragraph_is_one_rect_in_the_paragraph_direction() {
    let mut fixture = Fixture::new(&[HEBREW]);
    let rects = fixture.geometry().selection_rects(span(HEBREW, "English"));
    assert_eq!(rects.len(), 1, "{rects:?}");
    let rect = rects[0];
    assert!(rect.rtl && rect.contains_start && rect.contains_end, "{rect:?}");
    assert!(rect.rect.width > 40.0 && rect.rect.width < 80.0, "{rect:?}");
}

#[test]
fn a_hebrew_word_is_one_right_to_left_rect_no_wider_than_the_word() {
    let mut fixture = Fixture::new(&[HEBREW]);
    let rects = fixture.geometry().selection_rects(span(HEBREW, "שלום"));
    assert_eq!(rects.len(), 1, "{rects:?}");
    assert!(rects[0].rtl && rects[0].rect.width < 50.0 && rects[0].rect.width > 20.0, "{rects:?}");
}

#[test]
fn a_range_across_a_direction_change_splits_by_visual_run() {
    let mut fixture = Fixture::new(&[HEBREW]);
    let rects = fixture.geometry().selection_rects(span(HEBREW, "עם English"));
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert!(rects.iter().all(|rect| rect.rtl), "{rects:?}");
    let start = rects.iter().position(|rect| rect.contains_start).expect("start");
    let end = rects.iter().position(|rect| rect.contains_end).expect("end");
    assert_ne!(start, end, "{rects:?}");
    assert!(rects.iter().all(|rect| (rect.rect.y - rects[0].rect.y).abs() < 0.5), "{rects:?}");
}

#[test]
fn an_emoji_selection_covers_the_whole_glyph() {
    let line = "Emoji: 😀 😂 done";
    let mut fixture = Fixture::new(&[line]);
    let rects = fixture.geometry().selection_rects(span(line, "😀"));
    assert_eq!(rects.len(), 1, "{rects:?}");
    assert!(rects[0].rect.width > 14.0 && rects[0].rect.width < 30.0, "{rects:?}");
}

#[test]
fn a_selection_ending_at_a_paragraph_start_is_one_rect_to_the_line_end() {
    let mut fixture = Fixture::new(&["ab", "cd"]);
    let rects = fixture.geometry().selection_rects(1..3);
    assert_eq!(rects.len(), 1, "{rects:?}");
    assert!(rects[0].contains_start && rects[0].contains_end, "{rects:?}");
    assert!((rects[0].rect.x + rects[0].rect.width - 355.0).abs() < 0.5, "{rects:?}");
}

#[test]
fn a_selection_starting_at_a_paragraph_end_is_the_newline_rect() {
    let mut fixture = Fixture::new(&["ab", "cd"]);
    let rects = fixture.geometry().selection_rects(2..4);
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert!(rects[0].contains_start && rects[0].rect.width < 10.0, "{rects:?}");
    assert!(rects[1].contains_end, "{rects:?}");
}

#[test]
fn lines_inside_a_selection_reach_the_container_edges_like_text_kit() {
    let mut fixture = Fixture::new(&[LONG, "second"]);
    let rects = fixture.geometry().selection_rects(10..110);
    let right = 20.0 + 335.0;
    let first = rects.first().expect("first");
    assert!((first.rect.x + first.rect.width - right).abs() < 0.5, "{rects:?}");
    for middle in &rects[1..rects.len() - 1] {
        assert!((middle.rect.x - 20.0).abs() < 0.5 && (middle.rect.x + middle.rect.width - right).abs() < 0.5, "{rects:?}");
    }
    let last = rects.last().expect("last");
    assert!((last.rect.x - 20.0).abs() < 0.5 && last.rect.width < 100.0, "{rects:?}");
}

#[test]
fn a_hebrew_line_inside_a_selection_reaches_both_edges() {
    let mut fixture = Fixture::new(&[HEBREW, "next"]);
    let rects = fixture.geometry().selection_rects(0..HEBREW.encode_utf16().count() + 2);
    let hebrew: Vec<_> = rects.iter().filter(|rect| rect.rect.y < 50.0).collect();
    let left = hebrew.iter().map(|rect| rect.rect.x).fold(f64::MAX, f64::min);
    let right = hebrew.iter().map(|rect| rect.rect.x + rect.rect.width).fold(0.0, f64::max);
    assert!((left - 20.0).abs() < 0.5 && (right - 355.0).abs() < 0.5, "{rects:?}");
}

#[test]
fn a_caret_at_a_direction_boundary_follows_its_affinity() {
    let mut fixture = Fixture::new(&[HEBREW]);
    let english = span(HEBREW, "English");
    let word = fixture.geometry().selection_rects(english.clone())[0].rect;
    let downstream = fixture.geometry().caret_rect(Caret { offset: english.end, upstream: false });
    let upstream = fixture.geometry().caret_rect(Caret { offset: english.end, upstream: true });
    assert!((downstream.x - word.x).abs() < 0.5, "{downstream:?} {word:?}");
    assert!((upstream.x - (word.x + word.width)).abs() < 0.5, "{upstream:?} {word:?}");
}

fn edges(fixture: &mut Fixture, range: std::ops::Range<usize>) -> (f64, f64) {
    let rects = fixture.geometry().selection_rects(range);
    let rect = rects[0].rect;
    (rect.x, rect.x + rect.width)
}

#[test]
fn a_hit_on_the_outer_edges_of_an_english_word_in_hebrew_lands_on_the_hebrew_side() {
    let mut fixture = Fixture::new(&[HEBREW]);
    let english = span(HEBREW, "English");
    let (left, right) = edges(&mut fixture, english.clone());
    let y = fixture.geometry().caret_rect(caret(english.start)).y + 11.0;
    assert_eq!(fixture.geometry().closest(left + 1.0, y).offset, english.end);
    assert_eq!(fixture.geometry().closest(right - 1.0, y).offset, english.start);
    assert_eq!(fixture.geometry().closest(left + 12.0, y).offset, english.start + 1);
}

#[test]
fn an_english_word_starting_a_right_to_left_line_hits_the_line_start_at_its_right_edge() {
    let text = crate::note::SAMPLES[5];
    let mut fixture = Fixture::new(&[text]);
    let english = span(text, "English");
    let (_, right) = edges(&mut fixture, english.clone());
    let y = fixture.geometry().caret_rect(caret(english.start)).y + 11.0;
    assert_eq!(fixture.geometry().line_bounds(caret(english.start)).start, english.start);
    assert_eq!(fixture.geometry().closest(right - 1.0, y).offset, english.start);
}
