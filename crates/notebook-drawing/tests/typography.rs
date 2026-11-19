use notebook_drawing::{KindTypography, Typography};
use text_layout::ParagraphStyle;

#[test]
fn the_skeletons_text_size_sets_body_text_at_17_px_on_26_px_lines() {
    let typography = Typography::at_text_size(17);

    assert_eq!(
        typography.body,
        KindTypography {
            paragraph: ParagraphStyle {
                font_size: 17,
                line_height: 26,
                weight: 400,
                bold_weight: 700,
            },
            space_above: 0,
            space_below: 8,
        }
    );
    assert_eq!(
        typography.large_heading,
        KindTypography {
            paragraph: ParagraphStyle {
                font_size: 26,
                line_height: 34,
                weight: 650,
                bold_weight: 850,
            },
            space_above: 18,
            space_below: 6,
        }
    );
    assert_eq!(
        typography.small_heading,
        KindTypography {
            paragraph: ParagraphStyle {
                font_size: 20,
                line_height: 28,
                weight: 600,
                bold_weight: 800,
            },
            space_above: 12,
            space_below: 4,
        }
    );
    assert_eq!(
        (
            typography.indent_step,
            typography.marker_gap,
            typography.checkbox_size,
            typography.section_break_width,
            typography.caret_width
        ),
        (28, 8, 15, 84, 2)
    );
}

#[test]
fn every_text_size_scales_the_type_in_whole_pixels() {
    let sizes = [11, 12, 13, 14, 15, 16, 17, 18, 20, 22, 24].map(|text_size| {
        let typography = Typography::at_text_size(text_size);
        (
            typography.body.paragraph.font_size,
            typography.body.paragraph.line_height,
            typography.large_heading.paragraph.font_size,
            typography.large_heading.paragraph.line_height,
            typography.small_heading.paragraph.font_size,
            typography.small_heading.paragraph.line_height,
        )
    });

    assert_eq!(
        sizes,
        [
            (11, 17, 17, 22, 13, 18),
            (12, 18, 18, 24, 14, 20),
            (13, 20, 20, 26, 15, 21),
            (14, 21, 21, 28, 16, 23),
            (15, 23, 23, 30, 18, 25),
            (16, 24, 24, 32, 19, 26),
            (17, 26, 26, 34, 20, 28),
            (18, 28, 28, 36, 21, 30),
            (20, 31, 31, 40, 24, 33),
            (22, 34, 34, 44, 26, 36),
            (24, 37, 37, 48, 28, 40),
        ]
    );
}

#[test]
fn every_text_size_scales_the_spacing_and_the_list_markers() {
    let typography = Typography::at_text_size(20);

    assert_eq!(
        (
            typography.body.space_below,
            typography.large_heading.space_above,
            typography.large_heading.space_below,
            typography.small_heading.space_above,
            typography.small_heading.space_below,
        ),
        (9, 21, 7, 14, 5)
    );
    assert_eq!(
        (
            typography.indent_step,
            typography.marker_gap,
            typography.checkbox_size,
            typography.section_break_width,
            typography.caret_width
        ),
        (33, 9, 18, 99, 2)
    );
}

#[test]
fn the_smallest_text_size_keeps_every_space_and_marker_at_least_a_pixel() {
    let typography = Typography::at_text_size(11);

    assert_eq!(
        (
            typography.body.space_below,
            typography.large_heading.space_above,
            typography.large_heading.space_below,
            typography.small_heading.space_above,
            typography.small_heading.space_below,
        ),
        (5, 12, 4, 8, 3)
    );
    assert_eq!(
        (
            typography.indent_step,
            typography.marker_gap,
            typography.checkbox_size,
            typography.section_break_width,
            typography.caret_width
        ),
        (18, 5, 10, 54, 1)
    );
}
