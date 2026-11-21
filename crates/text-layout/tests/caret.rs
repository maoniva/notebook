use geometry::Point;
use text_layout::{CaretOffset, CaretPlace, Fonts, LineAffinity, Paragraph, ParagraphLayout};

use crate::paragraph::BODY;

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const NARROW: u16 = 360;

fn sample() -> ParagraphLayout {
    Fonts::bundled().lay_out_paragraph(Paragraph::plain(SAMPLE, BODY), NARROW)
}

const fn place(x: f32, line_top: u32) -> CaretPlace {
    CaretPlace {
        x,
        line_top,
        line_height: 26,
    }
}

#[test]
fn the_caret_at_the_start_sits_at_the_left_of_the_first_line() {
    assert_eq!(sample().caret_place(CaretOffset::after(0)), place(0.0, 0));
}

#[test]
fn the_caret_inside_a_word_sits_between_its_letters() {
    let paragraph = sample();
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(4)),
        place(38.308_105, 0)
    );
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(5)),
        place(48.717_285, 0)
    );
}

#[test]
fn the_caret_before_a_line_break_sits_after_the_last_letter_of_the_line() {
    assert_eq!(
        sample().caret_place(CaretOffset::after(32)),
        place(275.278_8, 0)
    );
}

#[test]
fn the_caret_at_a_line_break_sits_at_the_start_of_the_next_line() {
    let paragraph = sample();
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(33)),
        place(0.0, 26)
    );
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(117)),
        place(0.0, 78)
    );
}

#[test]
fn the_caret_at_the_end_sits_after_the_last_letter() {
    assert_eq!(
        sample().caret_place(CaretOffset::after(134)),
        place(144.167_97, 78)
    );
}

#[test]
fn the_caret_past_the_end_sits_at_the_end() {
    assert_eq!(
        sample().caret_place(CaretOffset::after(500)),
        place(144.167_97, 78)
    );
}

#[test]
fn the_caret_in_an_empty_paragraph_sits_at_its_left() {
    let paragraph = Fonts::bundled().lay_out_paragraph(Paragraph::plain("", BODY), NARROW);
    assert_eq!(paragraph.caret_place(CaretOffset::after(0)), place(0.0, 0));
}

#[test]
fn a_point_inside_a_word_hits_the_nearer_side_of_the_letter_under_it() {
    let paragraph = sample();
    assert_eq!(
        paragraph.text_offset_at(Point::new(40.0, 10.0)),
        CaretOffset::after(4)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(46.0, 10.0)),
        CaretOffset::after(5)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(40.0, 40.0)),
        CaretOffset::after(38)
    );
}

#[test]
fn a_point_left_of_a_line_hits_its_start() {
    let paragraph = sample();
    assert_eq!(
        paragraph.text_offset_at(Point::new(-30.0, 10.0)),
        CaretOffset::after(0)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(-30.0, 40.0)),
        CaretOffset::after(33)
    );
}

#[test]
fn a_point_past_the_end_of_a_line_that_breaks_hits_the_place_before_its_last_space() {
    let paragraph = sample();
    assert_eq!(
        paragraph.text_offset_at(Point::new(359.0, 10.0)),
        CaretOffset::after(32)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(359.0, 40.0)),
        CaretOffset::after(74)
    );
}

#[test]
fn a_point_past_the_end_of_the_last_line_hits_the_end() {
    assert_eq!(
        sample().text_offset_at(Point::new(359.0, 90.0)),
        CaretOffset::after(134)
    );
}

#[test]
fn a_point_above_or_below_the_paragraph_hits_its_first_or_last_line() {
    let paragraph = sample();
    assert_eq!(
        paragraph.text_offset_at(Point::new(-5.0, -20.0)),
        CaretOffset::after(0)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(359.0, 400.0)),
        CaretOffset::after(134)
    );
}

#[test]
fn a_point_in_an_empty_paragraph_hits_its_start() {
    let paragraph = Fonts::bundled().lay_out_paragraph(Paragraph::plain("", BODY), NARROW);
    assert_eq!(
        paragraph.text_offset_at(Point::new(50.0, 10.0)),
        CaretOffset::after(0)
    );
}

const LONG_WORD: &str =
    "Supercalifragilisticexpialidociousandthensomemorelettersuntilitcannotfit on one line.";

const fn at_line_end(text_offset: usize) -> CaretOffset {
    CaretOffset {
        text_offset,
        affinity: LineAffinity::Before,
    }
}

#[test]
fn a_point_past_the_end_of_a_line_broken_inside_a_word_hits_the_place_after_its_last_letter_on_that_line()
 {
    let paragraph = Fonts::bundled().lay_out_paragraph(Paragraph::plain(LONG_WORD, BODY), NARROW);
    assert_eq!(
        paragraph.text_offset_at(Point::new(359.0, 10.0)),
        at_line_end(43)
    );
    assert_eq!(paragraph.caret_place(at_line_end(43)), place(348.184_57, 0));
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(43)),
        place(0.0, 26)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(-5.0, 40.0)),
        CaretOffset::after(43)
    );
}

#[test]
fn the_caret_after_a_stretch_of_a_line_sits_as_far_right_as_the_stretch_is_wide_on_its_own() {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain(SAMPLE, BODY), NARROW);
    for (start, end) in [(0, 4), (0, 32), (117, 134)] {
        let alone = fonts.lay_out_paragraph(Paragraph::plain(&SAMPLE[start..end], BODY), NARROW);
        assert_eq!(
            paragraph.caret_place(CaretOffset::after(end)).x,
            alone.width(),
            "{start}..{end}"
        );
    }
}

#[test]
fn a_press_and_the_caret_on_a_line_more_than_65_535_pixels_down_a_paragraph_find_that_line() {
    let long_text = [SAMPLE; 900].join(" ");
    let paragraph = Fonts::bundled().lay_out_paragraph(Paragraph::plain(&long_text, BODY), NARROW);
    let end = long_text.len();

    assert_eq!(paragraph.height(), 78_000);
    assert_eq!(
        paragraph.caret_place(CaretOffset::after(end)),
        place(320.974_6, 77_974)
    );
    assert_eq!(
        paragraph.text_offset_at(Point::new(0.0, 77_000.0)),
        CaretOffset::after(119_913)
    );
}
