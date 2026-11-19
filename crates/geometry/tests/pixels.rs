use geometry::{
    pixels_from_f64, pixels_from_whole, whole_pixels_at_most, whole_pixels_covering,
    whole_pixels_toward_zero,
};

#[test]
fn a_whole_number_of_pixels_becomes_exactly_that_length() {
    assert_eq!(pixels_from_whole(0), 0.0);
    assert_eq!(pixels_from_whole(-78), -78.0);
    assert_eq!(pixels_from_whole(16_777_216), 16_777_216.0);
    assert_eq!(pixels_from_whole(-16_777_216), -16_777_216.0);
}

#[test]
fn a_length_rounds_down_to_whole_pixels_within_the_exact_range() {
    assert_eq!(whole_pixels_at_most(899.9), 899);
    assert_eq!(whole_pixels_at_most(900.0), 900);
    assert_eq!(whole_pixels_at_most(-0.5), -1);
    assert_eq!(whole_pixels_at_most(1.0e30), 16_777_216);
    assert_eq!(whole_pixels_at_most(-1.0e30), -16_777_216);
    assert_eq!(whole_pixels_at_most(f32::NAN), 0);
}

#[test]
fn a_length_rounds_toward_zero_or_up_to_cover_it() {
    assert_eq!(whole_pixels_toward_zero(77.9), 77);
    assert_eq!(whole_pixels_toward_zero(-77.9), -77);
    assert_eq!(whole_pixels_covering(899.1), 900);
    assert_eq!(whole_pixels_covering(900.0), 900);
    assert_eq!(whole_pixels_covering(-3.0), 0);
}

#[test]
fn a_length_measured_in_f64_becomes_the_nearest_f32() {
    assert_eq!(pixels_from_f64(1200.0), 1200.0);
    assert_eq!(pixels_from_f64(1200.0 / 1.25), 960.0);
    assert_eq!(pixels_from_f64(-0.1), -0.1);
    assert_eq!(pixels_from_f64(1.1), 1.1);
    assert_eq!(pixels_from_f64(123_456.789), 123_456.79);
}
