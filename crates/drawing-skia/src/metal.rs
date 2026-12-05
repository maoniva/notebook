mod foundation;
mod renderer;
mod texture;

pub use renderer::{
    Adapter, GraphicsCardRenderer, GraphicsCardUnavailable, NotDrawn, PreparationTimes,
    RendererPreparation,
};
pub use texture::MetalTexture;
