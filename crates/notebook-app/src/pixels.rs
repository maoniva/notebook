const LARGEST_EXACT_WHOLE: i32 = 1 << 24;

pub fn exact_f32(whole: i32) -> f32 {
    let high = i16::try_from(whole >> 16).unwrap_or_default();
    let low = u16::try_from(whole & 0xffff).unwrap_or_default();
    f32::from(high).mul_add(65_536.0, f32::from(low))
}

pub fn whole_at_most(length: f32) -> i32 {
    let mut low = -LARGEST_EXACT_WHOLE;
    let mut high = LARGEST_EXACT_WHOLE;
    if !(exact_f32(low)..exact_f32(high)).contains(&length) {
        return if length >= exact_f32(high) { high } else { low };
    }
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if exact_f32(middle) <= length {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

pub fn whole_toward_zero(length: f32) -> i32 {
    let floor = whole_at_most(length.abs());
    if length < 0.0 { -floor } else { floor }
}

pub fn whole_covering(length: f32) -> u32 {
    let floor = whole_at_most(length);
    let covering = if exact_f32(floor) < length {
        floor + 1
    } else {
        floor
    };
    u32::try_from(covering).unwrap_or(0)
}
