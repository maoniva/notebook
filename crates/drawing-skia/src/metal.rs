mod device;
mod foundation;
#[cfg(feature = "metal")]
mod renderer;
#[cfg(feature = "metal")]
mod texture;

pub use device::MetalDevice;
#[cfg(feature = "metal")]
pub use renderer::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, LONGEST_TEXTURE_SIDE, NotDrawn,
    PreparationTimes, RendererPreparation,
};
#[cfg(feature = "metal")]
pub use texture::{DrawnFrame, MetalTexture, TextureLike};
