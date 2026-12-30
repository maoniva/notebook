use host_ios::{KeyboardTops, height_covered, height_covered_of_moving_view};

#[test]
fn while_the_layout_guide_animates_the_keyboard_is_where_the_guide_shows_it() {
    let tops = KeyboardTops {
        guide_shown: 712.0,
        guide_laid_out: 539.0,
        announced_shown: Some(705.0),
    };

    assert_eq!(tops.on_screen(), 712.0);
}

#[test]
fn a_guide_laid_out_at_its_end_at_once_gives_way_to_the_announced_move_while_it_runs() {
    let tops = KeyboardTops {
        guide_shown: 874.0,
        guide_laid_out: 874.0,
        announced_shown: Some(731.0),
    };

    assert_eq!(tops.on_screen(), 731.0);
}

#[test]
fn with_no_announced_move_running_the_keyboard_is_where_the_still_guide_is() {
    let tops = KeyboardTops {
        guide_shown: 700.0,
        guide_laid_out: 700.0,
        announced_shown: None,
    };

    assert_eq!(tops.on_screen(), 700.0);
}

#[test]
fn a_guide_animating_with_no_announced_move_running_is_where_the_keyboard_is() {
    let tops = KeyboardTops {
        guide_shown: 801.0,
        guide_laid_out: 539.0,
        announced_shown: None,
    };

    assert_eq!(tops.on_screen(), 801.0);
}

#[test]
fn a_keyboard_covers_a_view_from_its_top_to_the_views_foot_and_never_more_than_the_view() {
    assert_eq!(height_covered(536.0, 200.0), 336.0);
    assert_eq!(height_covered(536.0, -40.0), 536.0);
    assert_eq!(height_covered(536.0, 535.5), 0.0);
    assert_eq!(height_covered(234.0, 400.0), 0.0);
}

#[test]
fn a_keyboard_that_rises_over_a_view_covers_what_it_covers_on_screen() {
    assert_eq!(height_covered_of_moving_view(542.0, 400.0, 234.0), 142.0);
}

#[test]
fn a_still_keyboard_covers_no_more_of_a_view_that_springs_back_than_once_the_view_is_back() {
    assert_eq!(height_covered_of_moving_view(542.0, 160.0, 234.0), 308.0);
}

#[test]
fn a_view_that_grew_with_no_keyboard_up_is_covered_by_none_though_the_guide_still_shows_its_old_place()
 {
    assert_eq!(height_covered_of_moving_view(434.0, 234.0, 434.0), 0.0);
}
