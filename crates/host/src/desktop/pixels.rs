pub fn nearest_f32(value: f64) -> f32 {
    value.to_string().parse().unwrap_or(f32::NAN)
}

pub fn device_pixels(length: u32) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}
