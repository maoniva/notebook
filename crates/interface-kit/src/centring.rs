/// Where a length `length` starts, centred in a room `room` long that starts at `start`, at a whole pixel.
#[must_use]
pub fn centred_start(start: f32, room: f32, length: f32) -> f32 {
    (start + (room - length) / 2.0).round()
}
