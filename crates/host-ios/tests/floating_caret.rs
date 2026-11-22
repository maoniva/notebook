use host_ios::{CaretBox, FloatingCaret, TextCaretLook, TextShown};

const SHOWN: TextShown = TextShown {
    top: 1250.0,
    bottom: 1728.0,
};

const TEXT_CARET_AT_THE_START: CaretBox = CaretBox {
    x: 4.0,
    y: 7.0,
    width: 2.0,
    height: 22.0,
};

fn to_hundredths(caret_box: Option<CaretBox>) -> Option<CaretBox> {
    let round = |points: f64| (points * 100.0).round() / 100.0;
    caret_box.map(|caret_box| CaretBox {
        x: round(caret_box.x),
        y: round(caret_box.y),
        width: round(caret_box.width),
        height: round(caret_box.height),
    })
}

#[test]
fn the_floating_caret_starts_centred_on_the_point_the_keyboard_gives() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);

    assert_eq!(
        caret.floating_box(TEXT_CARET_AT_THE_START),
        Some(CaretBox {
            x: 4.0,
            y: 7.0,
            width: 2.0,
            height: 22.0
        })
    );
}

#[test]
fn the_floating_caret_follows_the_point_by_fractions_of_a_point() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(49.3, 16.6);

    assert_eq!(
        to_hundredths(caret.floating_box(TEXT_CARET_AT_THE_START)),
        Some(CaretBox {
            x: 48.3,
            y: 5.6,
            width: 2.0,
            height: 22.0
        })
    );
}

#[test]
fn no_floating_caret_shows_before_the_keyboard_begins_or_after_it_ends() {
    let mut caret = FloatingCaret::default();
    assert_eq!(caret.floating_box(TEXT_CARET_AT_THE_START), None);
    caret.move_to(49.3, 16.6);
    assert!(!caret.is_floating());

    caret.begin(5.0, 18.0);
    assert!(caret.is_floating());
    caret.end();

    assert!(!caret.is_floating());
    assert_eq!(caret.floating_box(TEXT_CARET_AT_THE_START), None);
}

#[test]
fn the_caret_in_the_text_shows_as_usual_while_nothing_floats() {
    let caret = FloatingCaret::default();

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Usual
    );
}

#[test]
fn the_caret_in_the_text_fades_while_the_floating_caret_is_within_15_points() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(19.1, 18.0);

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Faded
    );
}

#[test]
fn the_caret_in_the_text_shows_as_a_ghost_while_the_floating_caret_is_further_than_15_points() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(20.5, 18.0);

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Ghost
    );
}

#[test]
fn the_caret_in_the_text_stays_faded_while_the_floating_caret_is_on_another_line() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(60.0, -4.0);

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Faded
    );
}

#[test]
fn the_caret_at_the_end_of_the_text_stays_faded_with_the_floating_caret_14_points_past_it() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(19.0, 20.0);

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Faded
    );
}

#[test]
fn the_floating_caret_goes_no_lower_than_the_middle_of_the_texts_last_caret() {
    let last_caret = CaretBox {
        x: 139.0,
        y: 391.0,
        width: 2.0,
        height: 20.0,
    };

    assert_eq!(
        FloatingCaret::kept_within_text(410.0, TEXT_CARET_AT_THE_START, last_caret),
        401.0
    );
}

#[test]
fn the_floating_caret_goes_no_higher_than_the_top_of_the_texts_first_caret() {
    let last_caret = CaretBox {
        x: 139.0,
        y: 391.0,
        width: 2.0,
        height: 20.0,
    };

    assert_eq!(
        FloatingCaret::kept_within_text(-30.0, TEXT_CARET_AT_THE_START, last_caret),
        7.0
    );
    assert_eq!(
        FloatingCaret::kept_within_text(200.0, TEXT_CARET_AT_THE_START, last_caret),
        200.0
    );
}

#[test]
fn the_floating_caret_scrolls_with_the_text_as_in_uitextview() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1641.0);
    caret.text_scrolled(240.0);

    assert_eq!(
        caret.floating_box(TEXT_CARET_AT_THE_START),
        Some(CaretBox {
            x: 4.0,
            y: 1630.0,
            width: 2.0,
            height: 22.0
        })
    );
}

#[test]
fn the_caret_in_the_text_follows_the_text_scrolling_down_on_the_last_line_shown() {
    let mut caret = FloatingCaret::default();
    caret.begin(49.3, 1720.0);

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN, 12.5),
        Some((49.3, 1717.0))
    );
}

#[test]
fn the_caret_in_the_text_follows_the_text_scrolling_up_on_the_first_line_shown() {
    let mut caret = FloatingCaret::default();
    caret.begin(49.3, 1260.0);

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN, -12.5),
        Some((49.3, 1261.0))
    );
}

#[test]
fn nothing_is_aimed_at_while_nothing_floats() {
    let caret = FloatingCaret::default();

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN, 12.5),
        None
    );
}

#[test]
fn the_keyboards_hit_test_inside_the_text_shown_lands_on_its_point() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1500.0);

    assert_eq!(
        caret.in_text_shown((5.0, 1700.0), 20.0, SHOWN),
        Some((5.0, 1700.0))
    );
}

#[test]
fn the_keyboards_hit_test_past_the_text_shown_lands_inside_it_before_any_scroll() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1500.0);

    assert_eq!(
        caret.in_text_shown((5.0, 1200.0), 20.0, SHOWN),
        Some((5.0, 1260.0))
    );
    assert_eq!(
        caret.in_text_shown((5.0, 2100.0), 20.0, SHOWN),
        Some((5.0, 1718.0))
    );
}

#[test]
fn after_the_text_scrolled_a_hit_test_past_the_text_shown_leaves_the_caret_where_the_scroll_put_it()
{
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1720.0);
    caret.text_scrolled(3000.0);

    assert_eq!(caret.in_text_shown((5.0, 1720.0), 20.0, SHOWN), None);
}

#[test]
fn a_new_float_clamps_its_hit_tests_again() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1720.0);
    caret.text_scrolled(3000.0);
    caret.end();
    caret.begin(5.0, 1500.0);

    assert_eq!(
        caret.in_text_shown((5.0, 1200.0), 20.0, SHOWN),
        Some((5.0, 1260.0))
    );
}

#[test]
fn the_ghost_fades_in_as_the_floating_caret_leaves_the_caret_in_the_text() {
    assert!(TextCaretLook::Ghost.fades_in_after(TextCaretLook::Faded));
    assert!(TextCaretLook::Ghost.fades_in_after(TextCaretLook::Usual));
}

#[test]
fn the_ghost_does_not_fade_in_again_while_it_shows_nor_the_faded_caret_ever() {
    assert!(!TextCaretLook::Ghost.fades_in_after(TextCaretLook::Ghost));
    assert!(!TextCaretLook::Faded.fades_in_after(TextCaretLook::Ghost));
    assert!(!TextCaretLook::Usual.fades_in_after(TextCaretLook::Ghost));
}
