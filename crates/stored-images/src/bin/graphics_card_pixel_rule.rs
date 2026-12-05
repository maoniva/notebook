//! Prints the counted pixel rule for a frame drawn on the graphics card, for the tools outside Rust that compare a
//! screen with a stored image, such as `tools/end-to-end-linux.py`: how much a channel of a pixel may differ before
//! the pixel counts, and how many pixels may differ by more, on one line.

fn main() {
    println!(
        "{} {}",
        stored_images::COUNTED_CHANNEL_DIFFERENCE,
        stored_images::GRAPHICS_CARD_PIXELS_DIFFERING
    );
}
