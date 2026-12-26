use drawing_skia::NotDrawn;

use crate::HandedOver;

/// Why a frame did not reach a layer, which keeps the last frame presented there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotPresented {
    /// The layer gave no drawable within its timeout. Its drawable size is never zero, since it is fitted to at least
    /// one pixel each way.
    NoDrawable,
    /// The layer over the selection gave none, once what goes onto the layer below it was handed to the graphics card.
    NoDrawableOverSelection,
    /// Skia did not draw the frame.
    NotDrawn(NotDrawn),
    /// The command queue gave no command buffer to present after.
    NoCommandBuffer,
}

impl NotPresented {
    /// What of the frame was handed to the graphics card, for [`crate::FrameOnScreen::drawn`].
    #[must_use]
    pub const fn handed_over(&self) -> HandedOver {
        match self {
            Self::NoDrawable => HandedOver::Nothing,
            Self::NoDrawableOverSelection | Self::NotDrawn(_) | Self::NoCommandBuffer => {
                HandedOver::Commands
            }
        }
    }

    /// The reason, as the frame log writes it.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::NoDrawable => "reason=no_drawable".to_owned(),
            Self::NoDrawableOverSelection => "reason=no_drawable_over_selection".to_owned(),
            Self::NotDrawn(not_drawn) => not_drawn.reason().to_owned(),
            Self::NoCommandBuffer => "reason=no_command_buffer".to_owned(),
        }
    }
}
