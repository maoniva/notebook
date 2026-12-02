//! Prints the most a frame drawn on the graphics card may differ from its stored image in any channel of any pixel,
//! for the tools outside Rust that compare a screen with a stored image, such as `tools/end-to-end-linux.py`.

fn main() {
    println!("{}", stored_images::GRAPHICS_CARD_CHANNEL_DIFFERENCE);
}
