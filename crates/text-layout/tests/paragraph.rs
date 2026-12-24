use text_layout::{
    CaretOffset, FontFamily, Fonts, LineLayout, Paragraph, ParagraphStyle, TextStyle,
};

const SAMPLE: &str = "Notebook keeps every note in one continuous scroll, so a person can read a whole notebook \
                      from top to bottom without opening anything.";

const NARROW: u16 = 360;

pub const BODY: ParagraphStyle = ParagraphStyle {
    family: FontFamily::Inter,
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

fn indented(text: &str, first_line_indent: u16) -> text_layout::ParagraphLayout {
    Fonts::bundled().lay_out_paragraph(
        Paragraph {
            first_line_indent,
            ..Paragraph::plain(text, BODY)
        },
        NARROW,
    )
}

#[test]
fn a_first_line_indent_moves_the_first_line_alone_and_narrows_it() {
    let paragraph = indented(SAMPLE, 60);
    let lines: Vec<_> = paragraph
        .lines()
        .iter()
        .map(|line| {
            let start = CaretOffset::after(line.text_range.start);
            (line.text_range.clone(), paragraph.caret_place(start).x)
        })
        .collect();
    assert_eq!(
        lines,
        [
            (0..33, 60.0),
            (33..75, 0.0),
            (75..117, 0.0),
            (117..134, 0.0)
        ]
    );
    assert_eq!(
        indented(SAMPLE, 100).lines()[0].text_range,
        0..29,
        "a line with less room breaks sooner"
    );
}

#[test]
fn an_empty_paragraph_holds_the_caret_at_its_first_line_indent() {
    assert_eq!(indented("", 60).caret_place(CaretOffset::after(0)).x, 60.0);
}

#[test]
fn the_digit_zero_is_as_wide_as_its_style_makes_it() {
    let mut fonts = Fonts::bundled();
    let widths = [
        BODY,
        ParagraphStyle {
            font_size: 34,
            ..BODY
        },
        BODY,
    ]
    .map(|style| fonts.digit_zero_width(style));
    assert_eq!(widths, [10.724_609, 21.449_219, 10.724_609]);
}

#[test]
fn a_line_too_wide_is_cut_with_an_ellipsis_in_place_of_going_on_below() {
    let mut fonts = Fonts::bundled();
    let whole = fonts.lay_out_paragraph(Paragraph::plain("December 19, 2026", BODY), u16::MAX);

    let fitting = fonts.lay_out_line_cut_to_width("December 19, 2026", BODY, TextStyle::PLAIN, 360);
    assert_eq!(fitting, whole);

    let cut = fonts.lay_out_line_cut_to_width("December 19, 2026", BODY, TextStyle::PLAIN, 100);
    let ellipsis_after_the_day =
        fonts.lay_out_paragraph(Paragraph::plain("December…", BODY), u16::MAX);
    assert_eq!(cut, ellipsis_after_the_day);
    assert_eq!(
        [(whole.width(), whole.height()), (cut.width(), cut.height())],
        [(156.901_37, 26), (97.044_43, 26)]
    );
}
