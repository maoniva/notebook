use notebook_drawing::{BlockLayout, lay_out_block};
use notebook_model::{Formats, Kind};
use text_layout::{Fonts, TextLayoutEnvironment};

use crate::blocks::{SAMPLE, block, block_with_spans};

const NARROW: TextLayoutEnvironment = TextLayoutEnvironment {
    text_width: 360,
    text_size: 17,
};

fn laid_out(block: &notebook_model::Block, list_number: Option<u32>) -> BlockLayout {
    lay_out_block(&mut Fonts::bundled(), block, list_number, NARROW)
}

fn line_ranges(layout: &BlockLayout) -> Vec<std::ops::Range<usize>> {
    layout
        .paragraph()
        .lines()
        .iter()
        .map(|line| line.text_range.clone())
        .collect()
}

fn shape(layout: &BlockLayout) -> (u32, u16, u16, Vec<std::ops::Range<usize>>) {
    (
        layout.height(),
        layout.text_left(),
        layout.text_top(),
        line_ranges(layout),
    )
}

#[test]
fn a_body_block_is_its_lines_and_the_space_below_them() {
    assert_eq!(
        shape(&laid_out(&block(Kind::Body, 0, SAMPLE), None)),
        (4 * 26 + 8, 0, 0, vec![0..33, 33..75, 75..117, 117..134])
    );
}

#[test]
fn an_empty_body_block_is_one_line_tall() {
    let (height, text_left, text_top, lines) = shape(&laid_out(&block(Kind::Body, 0, ""), None));

    assert_eq!((height, text_left, text_top, lines.len()), (34, 0, 0, 1));
    assert_eq!(lines[0], 0..0);
}

#[test]
fn a_large_heading_is_set_larger_with_space_above_and_below() {
    assert_eq!(
        shape(&laid_out(&block(Kind::LargeHeading, 0, SAMPLE), None)),
        (
            18 + 6 * 34 + 6,
            0,
            18,
            vec![0..26, 26..55, 55..81, 81..102, 102..125, 125..134]
        )
    );
}

#[test]
fn a_small_heading_is_set_between_body_and_large_heading() {
    assert_eq!(
        shape(&laid_out(&block(Kind::SmallHeading, 0, SAMPLE), None)),
        (
            12 + 4 * 28 + 4,
            0,
            12,
            vec![0..33, 33..68, 68..102, 102..134]
        )
    );
}

#[test]
fn a_list_items_text_sits_one_indent_step_right_with_its_marker_in_that_step() {
    let bullet = shape(&laid_out(&block(Kind::Bullet, 0, SAMPLE), None));
    let dash = shape(&laid_out(&block(Kind::Dash, 0, SAMPLE), None));
    let numbered = shape(&laid_out(&block(Kind::Numbered, 0, SAMPLE), Some(1)));
    let checkbox = shape(&laid_out(
        &block(Kind::Checkbox { checked: true }, 0, SAMPLE),
        None,
    ));

    assert_eq!(
        bullet,
        (4 * 26 + 8, 28, 0, vec![0..33, 33..75, 75..109, 109..134])
    );
    assert_eq!(dash, bullet);
    assert_eq!(numbered, bullet);
    assert_eq!(checkbox, bullet);
}

#[test]
fn each_step_of_indent_moves_a_block_right_and_narrows_it() {
    let body = shape(&laid_out(&block(Kind::Body, 2, SAMPLE), None));
    let bullet = shape(&laid_out(&block(Kind::Bullet, 2, SAMPLE), None));

    assert_eq!(
        body,
        (4 * 26 + 8, 56, 0, vec![0..33, 33..68, 68..102, 102..134])
    );
    assert_eq!(
        bullet,
        (
            5 * 26 + 8,
            84,
            0,
            vec![0..33, 33..68, 68..99, 99..125, 125..134]
        )
    );
}

#[test]
fn an_indent_never_takes_more_than_half_the_width_given_to_text() {
    let body = laid_out(&block(Kind::Body, 8, SAMPLE), None);
    let bullet = laid_out(&block(Kind::Bullet, 8, SAMPLE), None);

    assert_eq!((body.text_left(), bullet.text_left()), (180, 180));
}

#[test]
fn a_section_break_is_one_body_line_tall() {
    let layout = laid_out(&block(Kind::Body, 0, "***"), None);

    assert_eq!(layout.height(), 34);
}

#[test]
fn bold_spans_take_more_room_and_can_move_a_line_break() {
    let plain = line_ranges(&laid_out(&block(Kind::Body, 3, SAMPLE), None));
    let bold = line_ranges(&laid_out(
        &block_with_spans(Kind::Body, 3, SAMPLE, &[(0, 134, Formats::BOLD)]),
        None,
    ));

    assert_eq!(plain, [0..33, 33..68, 68..99, 99..125, 125..134]);
    assert_eq!(bold, [0..29, 29..57, 57..81, 81..109, 109..134]);
}

#[test]
fn underline_strikethrough_and_highlight_move_no_line_break() {
    let decorated = Formats::UNDERLINE
        .with(Formats::STRIKETHROUGH)
        .with(Formats::HIGHLIGHT);
    let layout = laid_out(
        &block_with_spans(Kind::Body, 0, SAMPLE, &[(0, 134, decorated)]),
        None,
    );

    assert_eq!(line_ranges(&layout), [0..33, 33..75, 75..117, 117..134]);
}

#[test]
fn a_numbered_items_layout_keeps_its_number() {
    let layout = laid_out(&block(Kind::Numbered, 0, "Third"), Some(3));

    assert_eq!(layout.list_number(), Some(3));
    assert_eq!(
        laid_out(&block(Kind::Bullet, 0, "Bullet"), Some(3)).list_number(),
        None
    );
}

#[test]
fn a_checkbox_list_item_s_checkbox_sits_in_the_marker_step_and_other_blocks_have_none() {
    use geometry::{Point, Rect, Size};
    assert_eq!(
        laid_out(&block(Kind::Checkbox { checked: false }, 0, SAMPLE), None).checkbox_rect(),
        Some(Rect::new(Point::new(5.0, 5.0), Size::new(15.0, 15.0)))
    );
    assert_eq!(
        laid_out(&block(Kind::Checkbox { checked: true }, 1, "Item"), None)
            .checkbox_rect()
            .map(|rect| rect.origin.x),
        Some(33.0)
    );
    assert_eq!(
        laid_out(&block(Kind::Bullet, 0, SAMPLE), None).checkbox_rect(),
        None
    );
}
