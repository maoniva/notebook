pub fn device_pixels(length: u32) -> u16 {
    u16::try_from(length).unwrap_or(u16::MAX)
}
