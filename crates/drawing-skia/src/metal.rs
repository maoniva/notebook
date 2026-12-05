mod foundation;
mod off_screen_contexts;
#[cfg(feature = "metal")]
mod renderer;
#[cfg(feature = "metal")]
mod texture;

pub use off_screen_contexts::MetalDevice;
#[cfg(feature = "metal")]
pub use renderer::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, NotDrawn, PreparationTimes,
    RendererPreparation,
};
#[cfg(feature = "metal")]
pub use texture::MetalTexture;
