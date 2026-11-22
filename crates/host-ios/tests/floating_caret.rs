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
fn the_caret_in_the_text_shows_as_a_ghost_when_the_floating_caret_is_a_line_above() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 18.0);
    caret.move_to(5.0, -4.0);

    assert_eq!(
        caret.text_caret_look(TEXT_CARET_AT_THE_START),
        TextCaretLook::Ghost
    );
}

#[test]
fn the_floating_caret_stays_on_screen_while_the_text_scrolls_under_it() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1641.0);
    caret.text_scrolled(240.0);

    assert_eq!(
        caret.floating_box(TEXT_CARET_AT_THE_START),
        Some(CaretBox {
            x: 4.0,
            y: 1870.0,
            width: 2.0,
            height: 22.0
        })
    );
}

#[test]
fn the_keyboards_later_points_land_where_the_text_has_scrolled_to() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1641.0);
    caret.text_scrolled(240.0);
    caret.move_to(5.0, 1652.8);

    assert_eq!(caret.in_text(5.0, 1652.8), (5.0, 1892.8));
    assert_eq!(
        caret.floating_box(TEXT_CARET_AT_THE_START),
        Some(CaretBox {
            x: 4.0,
            y: 1881.8,
            width: 2.0,
            height: 22.0
        })
    );
}

#[test]
fn a_new_float_starts_from_the_keyboards_own_point() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1641.0);
    caret.text_scrolled(240.0);
    caret.end();
    caret.begin(5.0, 18.0);

    assert_eq!(caret.in_text(5.0, 18.0), (5.0, 18.0));
}

#[test]
fn the_caret_in_the_text_follows_a_floating_caret_held_above_the_text_shown_from_inside_it() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1500.0);
    caret.text_scrolled(-300.0);

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN),
        Some((5.0, 1261.0))
    );
}

#[test]
fn the_caret_in_the_text_follows_a_floating_caret_held_below_the_text_shown_from_inside_it() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1752.8);

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN),
        Some((5.0, 1717.0))
    );
}

#[test]
fn the_caret_in_the_text_follows_a_floating_caret_within_the_text_shown_to_its_middle() {
    let mut caret = FloatingCaret::default();
    caret.begin(49.3, 1500.0);

    assert_eq!(
        caret.text_caret_aim(TEXT_CARET_AT_THE_START, SHOWN),
        Some((49.3, 1500.0))
    );
}

#[test]
fn the_keyboards_hit_test_past_the_text_shown_lands_inside_it() {
    let mut caret = FloatingCaret::default();
    caret.begin(5.0, 1500.0);
    caret.text_scrolled(-300.0);

    assert_eq!(
        caret.in_text_shown((5.0, 1500.0), 20.0, SHOWN),
        (5.0, 1260.0)
    );
    assert_eq!(
        caret.in_text_shown((5.0, 2100.0), 20.0, SHOWN),
        (5.0, 1718.0)
    );
    assert_eq!(
        caret.in_text_shown((5.0, 1700.0), 20.0, SHOWN),
        (5.0, 1400.0)
    );
}
