mod device;
mod linked_frameworks;
#[cfg(feature = "metal")]
mod renderer;
#[cfg(feature = "metal")]
mod texture;
#[cfg(feature = "metal")]
mod watched_command_queue;

pub use device::MetalDevice;
#[cfg(feature = "metal")]
pub use renderer::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, LONGEST_TEXTURE_SIDE, NotDrawn,
    PreparationTimes, RendererPreparation,
};
#[cfg(feature = "metal")]
pub use texture::{DrawnFrame, MetalTexture, TextureLike};
#[cfg(feature = "metal")]
pub use watched_command_queue::CommandWatcher;
