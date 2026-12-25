use drawing::Colour;
use geometry::share_of_the_way;

pub fn with_share_of_alpha(colour: Colour, share: u32) -> Colour {
    let alpha = share_of_the_way(0, u64::from(colour.alpha), share);
    Colour {
        alpha: u8::try_from(alpha).unwrap_or(colour.alpha),
        ..colour
    }
}
