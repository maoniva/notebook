use notebook_drawing::{BlockLayout, TextLayoutEnvironment, TypeSettings, lay_out_block};
use notebook_model::{Formats, Kind, ListPlace};
use text_layout::Fonts;

use crate::blocks::{SAMPLE, block, block_with_spans};

const NARROW: TextLayoutEnvironment = TextLayoutEnvironment {
    text_width: 360,
    narrow_room_beside_text: None,
    type_settings: TypeSettings::at_text_size(17),
};

fn laid_out(block: &notebook_model::Block, list_number: Option<u32>) -> BlockLayout {
    lay_out_block(
        &mut Fonts::bundled(),
        block,
        ListPlace {
            number: list_number,
            item_follows: false,
        },
        NARROW,
    )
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

const SPACED_APART: TextLayoutEnvironment = TextLayoutEnvironment {
    type_settings: TypeSettings {
        block_spacing: 10_000,
        list_item_spacing: 0,
        first_line_indent: 30_000,
        ..NARROW.type_settings
    },
    ..NARROW
};

fn laid_out_apart(block: &notebook_model::Block, item_follows: bool) -> BlockLayout {
    let list_place = ListPlace {
        number: None,
        item_follows,
    };
    lay_out_block(&mut Fonts::bundled(), block, list_place, SPACED_APART)
}

#[test]
fn an_item_has_the_space_between_list_items_below_it_while_another_follows_it() {
    let bullet = block(Kind::Bullet, 0, "Milk");
    let mut layout = laid_out_apart(&bullet, true);
    assert_eq!(layout.height(), 26);

    layout.set_item_follows(false);
    assert_eq!(layout.height(), 52);
    assert_eq!(laid_out_apart(&bullet, false).height(), 52);
}

#[test]
fn a_heading_in_a_list_keeps_its_own_space_below() {
    let heading = block(Kind::LargeHeading, 1, "Milk");
    let heights = [true, false].map(|follows| laid_out_apart(&heading, follows).height());
    assert_eq!(heights, [58, 58]);
}

#[test]
fn only_a_body_block_at_indent_0_starts_its_first_line_further_in() {
    let first_line_starts = |block: &notebook_model::Block| {
        laid_out_apart(block, false)
            .paragraph()
            .caret_place(text_layout::CaretOffset::after(0))
            .x
    };

    assert_eq!(first_line_starts(&block(Kind::Body, 0, SAMPLE)), 32.0);
    assert_eq!(first_line_starts(&block(Kind::Body, 0, "")), 32.0);
    for without in [
        block(Kind::Body, 1, SAMPLE),
        block(Kind::Body, 0, "***"),
        block(Kind::Bullet, 0, SAMPLE),
        block(Kind::Checkbox { checked: false }, 0, SAMPLE),
        block(Kind::LargeHeading, 0, SAMPLE),
        block(Kind::SmallHeading, 0, SAMPLE),
    ] {
        assert_eq!(first_line_starts(&without), 0.0, "{:?}", without.kind());
    }
}

fn laid_out_with_room_beside(kind: Kind, number: u32, room: Option<u16>) -> BlockLayout {
    lay_out_block(
        &mut Fonts::bundled(),
        &block(kind, 0, SAMPLE),
        ListPlace {
            number: Some(number),
            item_follows: false,
        },
        TextLayoutEnvironment {
            narrow_room_beside_text: room,
            ..NARROW
        },
    )
}

#[test]
fn an_item_moves_right_by_as_much_as_its_number_would_leave_the_screen() {
    let text_and_number_left = |number, room| {
        let layout = laid_out_with_room_beside(Kind::Numbered, number, room);
        let number_left = layout.list_marker_rect().expect("an item").origin.x;
        (layout.text_left(), number_left.floor())
    };

    assert_eq!(text_and_number_left(9, Some(4)), (28, 4.0));
    assert_eq!(text_and_number_left(100, None), (28, -13.0));
    assert_eq!(text_and_number_left(10_000, None).0, 28);
    assert_eq!(text_and_number_left(100, Some(14)), (28, -13.0));
    assert_eq!(text_and_number_left(100, Some(4)), (37, -4.0));
}

#[test]
fn an_item_with_a_narrow_marker_stays_where_it_is_however_little_room_is_beside_the_text() {
    for kind in [Kind::Bullet, Kind::Dash, Kind::Checkbox { checked: false }] {
        assert_eq!(
            laid_out_with_room_beside(kind, 100, Some(4)).text_left(),
            28
        );
    }
}

#[test]
fn a_caret_after_spaces_that_run_past_a_full_line_stops_only_at_the_end_of_a_narrow_room_beside_the_text()
 {
    let spaces = " ".repeat(120);
    let caret_left = |room| {
        let block = block(Kind::Body, 0, &spaces);
        let layout = lay_out_block(
            &mut Fonts::bundled(),
            &block,
            ListPlace::default(),
            TextLayoutEnvironment {
                narrow_room_beside_text: room,
                ..NARROW
            },
        );
        layout
            .caret_rect(notebook_model::TextPosition::end_of(&block))
            .origin
            .x
    };

    assert_eq!(caret_left(Some(4)), 362.0);
    assert_eq!(caret_left(None), 573.0);
}
