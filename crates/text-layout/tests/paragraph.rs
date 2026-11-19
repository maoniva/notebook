use text_layout::{Fonts, LineLayout, Paragraph, ParagraphStyle};

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const NARROW: u16 = 360;

pub const BODY: ParagraphStyle = ParagraphStyle {
    font_size: 17,
    line_height: 26,
    weight: 400,
    bold_weight: 700,
};

#[test]
fn a_paragraph_breaks_into_lines_at_the_text_width() {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain(SAMPLE, BODY), NARROW);
    let ranges: Vec<_> = paragraph
        .lines()
        .iter()
        .map(|line| line.text_range.clone())
        .collect();
    assert_eq!(ranges, [0..33, 33..75, 75..117, 117..134]);
}

#[test]
fn lines_are_a_whole_number_of_pixels_tall_and_stack_from_the_top() {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain(SAMPLE, BODY), NARROW);
    let placed: Vec<_> = paragraph
        .lines()
        .iter()
        .map(|line: &LineLayout| (line.top, line.height, line.baseline))
        .collect();
    assert_eq!(
        placed,
        [
            (0, 26, 19.0),
            (26, 26, 45.0),
            (52, 26, 71.0),
            (78, 26, 97.0)
        ]
    );
    assert_eq!(paragraph.height(), 104);
}

#[test]
fn a_word_longer_than_the_text_width_breaks_inside_the_word() {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(
        Paragraph::plain(
            "Supercalifragilisticexpialidociousandthensomemorelettersuntilitcannotfit on one line.",
            BODY,
        ),
        NARROW,
    );
    let ranges: Vec<_> = paragraph
        .lines()
        .iter()
        .map(|line| line.text_range.clone())
        .collect();
    assert_eq!(ranges, [0..43, 43..85]);
}

#[test]
fn an_empty_paragraph_is_one_line_tall() {
    let mut fonts = Fonts::bundled();
    let paragraph = fonts.lay_out_paragraph(Paragraph::plain("", BODY), NARROW);
    assert_eq!(paragraph.height(), 26);
}
