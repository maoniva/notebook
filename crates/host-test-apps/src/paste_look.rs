use drawing::{Colour, PasteControlColours};
use interface_kit::PasteControlLook;

/// How the platform's paste control looks on the pages that lay one: white on blue, taking presses.
pub const PASTE_LOOK: PasteControlLook = PasteControlLook {
    colours: PasteControlColours {
        ink: Colour::WHITE,
        fill: Colour::opaque(0, 90, 200),
    },
    takes_presses: true,
};
