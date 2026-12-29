use notebook_drawing::{
    KindTypography, NoteDateTypeSettings, TextLayoutEnvironment, TypeSettings, Typography,
};
use text_layout::{FontFamily, ParagraphStyle};

#[test]
fn the_skeletons_text_size_sets_body_text_at_17_px_on_26_px_lines() {
    let typography = Typography::of(TypeSettings::at_text_size(17));

    assert_eq!(
        typography.body,
        KindTypography {
            paragraph: ParagraphStyle {
                family: FontFamily::System,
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
                family: FontFamily::System,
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
                family: FontFamily::System,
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
        let typography = Typography::of(TypeSettings::at_text_size(text_size));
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
    let typography = Typography::of(TypeSettings::at_text_size(20));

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
    let typography = Typography::of(TypeSettings::at_text_size(11));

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

#[test]
fn the_spaces_of_body_text_at_their_defaults_are_the_tables_at_every_text_size() {
    let spaces: Vec<(u16, u16)> = (10..=32)
        .map(|text_size| {
            let typography = Typography::of(TypeSettings::at_text_size(text_size));
            (
                typography.body.space_below,
                typography.space_between_list_items,
            )
        })
        .collect();

    let expected = [
        5, 5, 6, 6, 7, 7, 8, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15,
    ];
    assert_eq!(spaces, expected.map(|space| (space, space)));
}

#[test]
fn the_line_height_scales_every_kinds_lines_in_proportion_and_leaves_the_rest_of_a_heading() {
    let lines_at = |line_height| {
        let typography = Typography::of(TypeSettings {
            line_height,
            ..TypeSettings::at_text_size(17)
        });
        [
            typography.body,
            typography.large_heading,
            typography.small_heading,
        ]
        .map(|kind| {
            (
                kind.paragraph.font_size,
                kind.paragraph.line_height,
                kind.space_above,
                kind.space_below,
            )
        })
    };

    assert_eq!(
        lines_at(10_000),
        [(17, 17, 0, 5), (26, 22, 18, 6), (20, 18, 12, 4)]
    );
    assert_eq!(
        lines_at(20_000),
        [(17, 34, 0, 10), (26, 44, 18, 6), (20, 37, 12, 4)]
    );
    assert_eq!(
        lines_at(25_000),
        [(17, 43, 0, 13), (26, 56, 18, 6), (20, 46, 12, 4)]
    );
}

#[test]
fn each_spacing_is_a_share_of_a_line_of_body_text() {
    let spaces = [(0, 10_000), (5_000, 0), (10_000, 5_000)].map(|(blocks, items)| {
        let typography = Typography::of(TypeSettings {
            block_spacing: blocks,
            list_item_spacing: items,
            ..TypeSettings::at_text_size(17)
        });
        (
            typography.body.space_below,
            typography.space_between_list_items,
        )
    });
    assert_eq!(spaces, [(0, 26), (13, 0), (26, 13)]);

    let on_taller_lines = Typography::of(TypeSettings {
        line_height: 25_000,
        block_spacing: 10_000,
        ..TypeSettings::at_text_size(13)
    });
    assert_eq!(
        (
            on_taller_lines.body.paragraph.line_height,
            on_taller_lines.body.space_below
        ),
        (33, 33)
    );
}

#[test]
fn every_weight_keeps_its_distance_from_body_texts() {
    let weights = [300, 350, 400].map(|weight| {
        let typography = Typography::of(TypeSettings {
            weight,
            ..TypeSettings::at_text_size(17)
        });
        [
            typography.body,
            typography.large_heading,
            typography.small_heading,
        ]
        .map(|kind| (kind.paragraph.weight, kind.paragraph.bold_weight))
    });

    assert_eq!(
        weights,
        [
            [(300, 600), (550, 750), (500, 700)],
            [(350, 650), (600, 800), (550, 750)],
            [(400, 700), (650, 850), (600, 800)],
        ]
    );
}

#[test]
fn every_kind_is_set_in_the_family_chosen_at_weights_it_has() {
    let typography = Typography::of(TypeSettings {
        family: FontFamily::EbGaramond,
        ..with_note_date(0, 1)
    });
    let families_and_weights = [
        typography.body,
        typography.large_heading,
        typography.small_heading,
        typography.note_date.expect("a note date shows"),
    ]
    .map(|kind| {
        (
            kind.paragraph.family,
            kind.paragraph.weight,
            kind.paragraph.bold_weight,
        )
    });

    assert_eq!(
        families_and_weights,
        [
            (FontFamily::EbGaramond, 400, 700),
            (FontFamily::EbGaramond, 650, 800),
            (FontFamily::EbGaramond, 600, 800),
            (FontFamily::EbGaramond, 400, 700),
        ]
    );
}

#[test]
fn a_fingerprint_is_left_as_it_is_at_the_defaults_and_differs_for_each_setting_changed() {
    let fonts = *b"measured";
    let defaults = TypeSettings::at_text_size(17);
    assert_eq!(defaults.fingerprint(fonts), fonts);
    assert_eq!(TypeSettings::at_text_size(32).fingerprint(fonts), fonts);

    let changed = [
        TypeSettings {
            family: FontFamily::EbGaramond,
            ..defaults
        },
        TypeSettings {
            line_height: 10_000,
            ..defaults
        },
        TypeSettings {
            weight: 300,
            ..defaults
        },
        TypeSettings {
            block_spacing: 0,
            ..defaults
        },
        TypeSettings {
            list_item_spacing: 0,
            ..defaults
        },
        TypeSettings {
            first_line_indent: 10_000,
            ..defaults
        },
        with_note_date(0, 1),
        with_note_date(0, 2),
        with_note_date(10_000, 1),
    ];
    let mut fingerprints: Vec<[u8; 8]> = changed
        .iter()
        .map(|settings| settings.fingerprint(fonts))
        .collect();
    fingerprints.push(fonts);
    fingerprints.sort_unstable();
    fingerprints.dedup();
    assert_eq!(fingerprints.len(), 10);
}

#[test]
fn a_fingerprint_differs_for_each_room_beside_the_text_narrower_than_the_default_side_margin() {
    let fonts = *b"measured";
    let fingerprint = |narrow_room_beside_text| {
        TextLayoutEnvironment {
            text_width: 360,
            narrow_room_beside_text,
            type_settings: TypeSettings::at_text_size(17),
        }
        .fingerprint(fonts)
    };

    assert_eq!(fingerprint(None), fonts);
    assert_ne!(fingerprint(Some(23)), fonts);
    assert_ne!(fingerprint(Some(4)), fingerprint(Some(23)));
}

const fn with_note_date(size: u32, space_below: u8) -> TypeSettings {
    TypeSettings {
        note_date: Some(NoteDateTypeSettings { size, space_below }),
        ..TypeSettings::at_text_size(17)
    }
}

#[test]
fn a_note_date_goes_from_body_text_to_a_large_heading_with_whole_lines_of_body_text_below() {
    let note_dates = [(0, 0), (5_000, 1), (10_000, 3)].map(|(size, space_below)| {
        let typography = Typography::of(with_note_date(size, space_below));
        let note_date = typography.note_date.expect("a note date shows");
        (
            note_date.paragraph.font_size,
            note_date.paragraph.line_height,
            note_date.paragraph.weight,
            note_date.space_below,
            typography.note_date_height(),
        )
    });
    assert_eq!(
        note_dates,
        [
            (17, 26, 400, 0, 26),
            (22, 30, 400, 26, 56),
            (26, 34, 400, 78, 112),
        ]
    );

    let without = Typography::of(TypeSettings::at_text_size(17));
    assert_eq!((without.note_date, without.note_date_height()), (None, 0));
}

#[test]
fn a_line_is_body_texts_line_height_before_it_is_rounded() {
    assert_eq!(
        TypeSettings::at_text_size(17).line_in_ten_thousandths(),
        260_000
    );
    assert_eq!(
        TypeSettings::at_text_size(13).line_in_ten_thousandths(),
        198_824
    );
    let twice_as_tall = TypeSettings {
        line_height: 30588,
        ..TypeSettings::at_text_size(17)
    };
    assert_eq!(twice_as_tall.line_in_ten_thousandths(), 520_000);
}
