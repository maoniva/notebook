use geometry::{opacity_nearest, whole_count_nearest};

#[test]
fn an_opacity_is_the_nearest_whole_255th_held_to_its_range() {
    assert_eq!(opacity_nearest(127.5), 128);
    assert_eq!(opacity_nearest(127.49), 127);
    assert_eq!(opacity_nearest(-3.0), 0);
    assert_eq!(opacity_nearest(300.0), 255);
    assert_eq!(opacity_nearest(f64::NAN), 0);
}

#[test]
fn a_count_is_the_nearest_whole_number_and_none_below_zero() {
    assert_eq!(whole_count_nearest(2.5), 3);
    assert_eq!(whole_count_nearest(2.49), 2);
    assert_eq!(whole_count_nearest(-4.0), 0);
    assert_eq!(whole_count_nearest(f64::NAN), 0);
}
