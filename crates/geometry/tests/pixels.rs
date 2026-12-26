use geometry::{
    Scale, pixels_from_f64, pixels_from_whole, pixels_from_whole_u32, pixels_from_whole_usize,
    pixels_on_whole_device_pixels, whole_pixels_at_least, whole_pixels_at_most,
    whole_pixels_covering, whole_pixels_i64_as_f64, whole_pixels_nearest, whole_pixels_toward_zero,
    whole_pixels_u16,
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
fn a_length_rounds_down_beside_whole_pixels_up_to_the_ends_of_the_exact_range() {
    assert_eq!(whole_pixels_at_most(0.999), 0);
    assert_eq!(whole_pixels_at_most(-0.0), 0);
    assert_eq!(whole_pixels_at_most(-1.0), -1);
    assert_eq!(whole_pixels_at_most(-1.001), -2);
    assert_eq!(whole_pixels_at_most(65_535.99), 65_535);
    assert_eq!(whole_pixels_at_most(-65_536.01), -65_537);
    assert_eq!(whole_pixels_at_most(8_388_607.5), 8_388_607);
    assert_eq!(whole_pixels_at_most(-8_388_607.5), -8_388_608);
    assert_eq!(whole_pixels_at_most(16_777_215.0), 16_777_215);
    assert_eq!(whole_pixels_at_most(-16_777_215.0), -16_777_215);
}

#[test]
fn a_length_rounds_up_to_whole_pixels_either_side_of_zero() {
    assert_eq!(whole_pixels_at_least(899.1), 900);
    assert_eq!(whole_pixels_at_least(900.0), 900);
    assert_eq!(whole_pixels_at_least(-0.5), 0);
    assert_eq!(whole_pixels_at_least(-1.5), -1);
    assert_eq!(whole_pixels_at_least(f32::NAN), 0);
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

#[test]
fn whole_pixels_count_from_zero_and_round_to_the_nearest() {
    assert_eq!(pixels_from_whole_u32(70_000), 70_000.0);
    assert_eq!(pixels_from_whole_u32(u32::MAX), 2_147_483_600.0);
    assert_eq!(pixels_from_whole_usize(70_000), 70_000.0);
    assert_eq!(pixels_from_whole_usize(usize::MAX), 2_147_483_600.0);
    assert_eq!(whole_pixels_u16(65_535), 65_535);
    assert_eq!(whole_pixels_u16(70_000), 65_535);
    assert_eq!(whole_pixels_nearest(2.5), 3);
    assert_eq!(whole_pixels_nearest(2.49), 2);
    assert_eq!(whole_pixels_nearest(-2.5), -3);
    assert_eq!(whole_pixels_nearest(f64::NAN), 0);
}

#[test]
fn a_point_rounds_to_the_nearest_device_pixel_halves_away_from_zero() {
    assert_eq!(
        geometry::Point::new(12.5, -0.25).rounded_to_device_pixels(1.0),
        geometry::Point::new(13.0, -0.0)
    );
    assert_eq!(
        geometry::Point::new(12.4, 7.3).rounded_to_device_pixels(2.0),
        geometry::Point::new(12.5, 7.5)
    );
}

#[test]
fn a_length_rounds_to_the_nearest_whole_device_pixel_at_its_scale() {
    assert_eq!(pixels_on_whole_device_pixels(89.42, Scale(2.0)), 89.5);
    assert_eq!(pixels_on_whole_device_pixels(89.2, Scale(2.0)), 89.0);
    assert_eq!(pixels_on_whole_device_pixels(0.3, Scale(2.0)), 0.5);
    assert_eq!(pixels_on_whole_device_pixels(0.2, Scale(2.0)), 0.0);
    assert_eq!(pixels_on_whole_device_pixels(10.25, Scale(1.0)), 10.0);
    assert_eq!(pixels_on_whole_device_pixels(10.25, Scale(0.0)), 10.25);
}

#[test]
fn whole_pixels_either_side_of_zero_are_kept_within_i32_as_an_f64() {
    assert_eq!(
        whole_pixels_i64_as_f64(-600).to_bits(),
        (-600.0_f64).to_bits()
    );
    assert_eq!(
        whole_pixels_i64_as_f64(i64::MIN).to_bits(),
        (-2_147_483_648.0_f64).to_bits()
    );
    assert_eq!(
        whole_pixels_i64_as_f64(i64::MAX).to_bits(),
        2_147_483_647.0_f64.to_bits()
    );
}
