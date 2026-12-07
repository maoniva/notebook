use std::time::Duration;

use host_contract::{HostTime, PointerKind};
use interface_kit::{
    BarAppearance, BarLook, BarMotion, Easing, FadeTimes, Theme, bar_group_numbers, bar_look,
};

const fn at(millis: u64) -> HostTime {
    HostTime(Duration::from_millis(millis))
}

const fn finger() -> BarMotion {
    Theme::LIGHT.for_pointer(PointerKind::Finger).bar_motion
}

const fn look(opacity: u8, scale: f32) -> BarLook {
    BarLook { opacity, scale }
}

fn rounded(look: BarLook) -> BarLook {
    BarLook {
        scale: (look.scale * 10_000.0).round() / 10_000.0,
        ..look
    }
}

#[test]
fn with_a_mouse_a_bar_shows_whole_at_once_and_fades_out_over_240_ms_easing_out_as_a_cubic() {
    let motion = Theme::LIGHT.for_pointer(PointerKind::Mouse).bar_motion;
    assert_eq!(
        motion,
        BarMotion::Fade(FadeTimes {
            in_millis: 0,
            out_millis: 240,
            out_easing: Easing::CubicOut,
        })
    );
    let mut appearance = BarAppearance::default();
    assert!(appearance.show(true, at(0), motion));
    assert_eq!(appearance.look(at(0), motion), look(255, 1.0));
    assert!(appearance.is_whole(at(0), motion));
    appearance.show(false, at(10), motion);
    assert_eq!(appearance.look(at(70), motion), look(108, 1.0));
    assert!(!appearance.is_still(at(70), motion));
    assert!(appearance.is_still(at(250), motion));
}

#[test]
fn with_a_finger_a_bar_grows_in_from_a_fifth_of_its_size_on_a_spring_and_is_whole_after_266_ms() {
    let motion = finger();
    let mut appearance = BarAppearance::default();
    assert_eq!(appearance.look(at(0), motion), look(0, 0.2));
    assert!(appearance.show(true, at(0), motion));
    assert_eq!(rounded(appearance.look(at(0), motion)), look(0, 0.2));
    assert_eq!(rounded(appearance.look(at(30), motion)), look(70, 0.4211));
    assert_eq!(rounded(appearance.look(at(60), motion)), look(164, 0.7139));
    assert_eq!(rounded(appearance.look(at(100), motion)), look(232, 0.9285));
    assert_eq!(rounded(appearance.look(at(200), motion)), look(255, 1.0044));
    assert!(!appearance.is_whole(at(265), motion));
    assert_eq!(appearance.look(at(266), motion), look(255, 1.0));
    assert!(appearance.is_whole(at(266), motion));
    assert!(appearance.is_still(at(266), motion));
}

#[test]
fn with_a_finger_a_bar_shrinks_away_on_a_spring_and_is_still_once_it_draws_nothing() {
    let motion = finger();
    let mut appearance = BarAppearance::default();
    appearance.show(true, at(0), motion);
    assert!(appearance.show(false, at(300), motion));
    assert_eq!(rounded(appearance.look(at(300), motion)), look(255, 1.0));
    assert!(!appearance.is_whole(at(300), motion));
    assert_eq!(rounded(appearance.look(at(330), motion)), look(200, 0.8289));
    assert_eq!(rounded(appearance.look(at(360), motion)), look(117, 0.5686));
    assert_eq!(rounded(appearance.look(at(400), motion)), look(42, 0.3323));
    assert_eq!(rounded(appearance.look(at(450), motion)), look(6, 0.218));
    assert!(!appearance.is_still(at(450), motion));
    assert_eq!(rounded(appearance.look(at(500), motion)), look(0, 0.1956));
    assert!(appearance.is_still(at(500), motion));
}

#[test]
fn a_grow_or_a_shrink_turned_back_starts_its_spring_from_where_the_bar_was() {
    let motion = finger();
    let mut appearance = BarAppearance::default();
    appearance.show(true, at(0), motion);
    appearance.show(false, at(60), motion);
    assert_eq!(rounded(appearance.look(at(60), motion)), look(164, 0.7139));
    assert_eq!(rounded(appearance.look(at(120), motion)), look(75, 0.4367));
    appearance.show(true, at(120), motion);
    assert_eq!(rounded(appearance.look(at(120), motion)), look(75, 0.4367));
    assert_eq!(rounded(appearance.look(at(180), motion)), look(191, 0.7985));
    assert_eq!(appearance.look(at(386), motion), look(255, 1.0));
    assert!(appearance.is_whole(at(386), motion));
}

#[test]
fn a_bar_shown_again_once_it_has_shrunk_to_nothing_grows_from_nothing() {
    let motion = finger();
    let mut appearance = BarAppearance::default();
    appearance.show(true, at(0), motion);
    appearance.show(false, at(300), motion);
    appearance.show(true, at(600), motion);
    assert_eq!(rounded(appearance.look(at(630), motion)), look(70, 0.4211));
}

#[test]
fn a_bar_coming_by_a_finger_starts_at_no_opacity_and_a_fifth_of_its_size_about_the_point_it_grows_from()
 {
    let grows_from = geometry::Point::new(48.5, 349.0);

    assert_eq!(bar_look(0.0, finger()), look(0, 0.2));
    assert_eq!(
        bar_group_numbers(0.0, finger(), grows_from).scaling,
        geometry::Scaling::new(grows_from, 0.2)
    );
}
