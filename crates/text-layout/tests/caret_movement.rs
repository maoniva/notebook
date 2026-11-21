use text_layout::{CaretOffset, Fonts, LineAffinity, Paragraph, ParagraphLayout};

use crate::paragraph::BODY;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const NARROW: u16 = 360;

fn laid_out(text: &str) -> ParagraphLayout {
    Fonts::bundled().lay_out_paragraph(Paragraph::plain(text, BODY), NARROW)
}

#[test]
fn the_character_after_an_offset_ends_at_the_next_caret_stop_across_lines() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.character_after(4),
            paragraph.character_after(32),
            paragraph.character_after(133),
            paragraph.character_after(134),
        ],
        [Some(5), Some(33), Some(134), None]
    );
}

#[test]
fn the_character_before_an_offset_starts_at_the_caret_stop_before_it_across_lines() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.character_before(5),
            paragraph.character_before(33),
            paragraph.character_before(1),
            paragraph.character_before(0),
        ],
        [Some(4), Some(32), Some(0), None]
    );
}

#[test]
fn a_letter_with_a_combining_mark_is_one_character() {
    let paragraph = laid_out("Cafe\u{301} au lait");
    assert_eq!(
        [paragraph.character_after(3), paragraph.character_before(6)],
        [Some(6), Some(3)]
    );
}

#[test]
fn an_empty_paragraph_has_no_character_on_either_side() {
    let paragraph = laid_out("");
    assert_eq!(
        [paragraph.character_after(0), paragraph.character_before(0)],
        [None, None]
    );
}

#[test]
fn a_line_starts_where_its_text_starts_and_a_broken_line_ends_before_its_last_space() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.line_start(CaretOffset::after(40)),
            paragraph.line_end(CaretOffset::after(40)).text_offset,
            paragraph.line_start(CaretOffset::after(33)),
            paragraph.line_end(CaretOffset::after(0)).text_offset,
            paragraph.line_start(CaretOffset::after(32)),
            paragraph.line_end(CaretOffset::after(120)).text_offset,
        ],
        [33, 74, 33, 32, 0, 134]
    );
}

#[test]
fn the_word_end_after_an_offset_is_the_end_of_the_word_it_is_in_or_the_next() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.word_end_after(0),
            paragraph.word_end_after(8),
            paragraph.word_end_after(46),
            paragraph.word_end_after(50),
            paragraph.word_end_after(133),
        ],
        [Some(8), Some(14), Some(50), Some(54), None]
    );
}

#[test]
fn the_word_start_before_an_offset_is_the_start_of_the_word_it_is_in_or_the_one_before() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.word_start_before(134),
            paragraph.word_start_before(52),
            paragraph.word_start_before(3),
            paragraph.word_start_before(0),
        ],
        [Some(125), Some(44), Some(0), None]
    );
}

#[test]
fn a_word_holds_its_apostrophe_and_ignores_punctuation_around_it() {
    let paragraph = laid_out("\"Don't,\" she said.");
    assert_eq!(
        [
            paragraph.word_end_after(0),
            paragraph.word_start_before(6),
            paragraph.word_end_after(6),
        ],
        [Some(6), Some(1), Some(12)]
    );
}

#[test]
fn the_line_of_an_offset_is_the_one_it_starts_or_sits_in() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.line_of(CaretOffset::after(0)),
            paragraph.line_of(CaretOffset::after(32)),
            paragraph.line_of(CaretOffset::after(33)),
            paragraph.line_of(CaretOffset::after(134)),
        ],
        [0, 0, 1, 3]
    );
}

#[test]
fn the_text_offset_on_a_line_across_from_a_place_is_its_nearest_caret_stop() {
    let paragraph = laid_out(SAMPLE);
    assert_eq!(
        [
            paragraph.text_offset_on_line(1, 40.0).text_offset,
            paragraph.text_offset_on_line(0, 359.0).text_offset,
            paragraph.text_offset_on_line(3, 359.0).text_offset,
            paragraph.text_offset_on_line(1, -10.0).text_offset,
        ],
        [38, 32, 134, 33]
    );
}

#[test]
fn a_line_broken_inside_a_word_ends_after_its_last_letter_on_that_line() {
    let paragraph = laid_out(
        "Supercalifragilisticexpialidociousandthensomemorelettersuntilitcannotfit on one line.",
    );
    let line_end = CaretOffset {
        text_offset: 43,
        affinity: LineAffinity::Before,
    };
    assert_eq!(paragraph.line_end(CaretOffset::after(10)), line_end);
    assert_eq!(paragraph.line_end(line_end), line_end);
    assert_eq!(
        [
            paragraph.line_of(line_end),
            paragraph.line_of(CaretOffset::after(43)),
            paragraph.line_start(line_end),
            paragraph.line_start(CaretOffset::after(43)),
        ],
        [0, 1, 0, 43]
    );
    assert_eq!(paragraph.text_offset_on_line(0, 359.0), line_end);
    assert_eq!(
        paragraph.line_end(CaretOffset::after(43)),
        CaretOffset::after(85)
    );
}
