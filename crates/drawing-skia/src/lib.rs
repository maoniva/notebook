//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests and for the Linux host's frames drawn again on the
//! processor that `NOTEBOOK_PROCESSOR_FRAME` asks for. Glyphs are drawn by Skia's font machinery from the
//! glyph ids and places the display list gives, unhinted. A platform view slot draws nothing: a host that lays views
//! of the platform's draws the list onto the surfaces [`SurfaceSplitter`] splits it onto, and one that lays none draws
//! the whole list. A graphics card renderer warms up
//! (`FrameRenderer::warm_up`) by drawing a display list off the screen onto a texture made as its target is.
//!
//! [`SurfaceSplitter`] works out from the ink of each item which surfaces a list needs around the platform's views.
//!
//! With the feature `vulkan`, [`GraphicsCardRenderer`] draws with Skia's Ganesh engine on Vulkan, through `ash`, onto
//! a swapchain of our own on a window or onto a surface off the screen, on a graphics card or on the software driver
//! with the same code. With the feature `metal`, [`GraphicsCardRenderer`] draws with Ganesh on Metal onto Metal
//! textures, with glyphs by Core Text, and the crate links Foundation and CoreGraphics, which Skia's Metal code calls
//! and skia-bindings names only for macOS. The two features name the same types, and a build turns on one of them.
//!
//! With any of them, or with `graphite-vulkan` or `graphite-metal` in their place, [`OffScreenDrawing`] draws into a
//! texture off the screen with the build's engine and times the main thread and the graphics card apart: the drawing
//! of the Graphite comparison. No prebuilt file of Skia holds Ganesh and Graphite together, so a build has one.

mod display_list_drawing;
#[cfg(feature = "vulkan")]
mod graphics_card;
mod image;
mod ink_bounds;
#[cfg(feature = "metal-device")]
mod metal;
#[cfg(feature = "vulkan")]
mod not_presented;
#[cfg(any(
    feature = "vulkan",
    feature = "metal",
    feature = "graphite-vulkan",
    feature = "graphite-metal"
))]
mod off_screen;
mod processor;
mod shadow_images;
mod surfaces;
mod typefaces;
#[cfg(feature = "vulkan-device")]
mod vulkan;
#[cfg(any(feature = "vulkan", feature = "metal"))]
mod warm_up;

#[cfg(feature = "vulkan")]
pub use graphics_card::{
    Card, CardChoice, FRAMES_MADE_AGAIN_BEFORE_GIVING_UP, FRAMES_REFUSED_BEFORE_GIVING_UP,
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, NotPresented,
    NotPresentedInARow, PreparationTimes, RendererPreparation, RendererSettings, SwapchainStatus,
    WindowHandles,
};
#[cfg(feature = "webgl")]
mod webgl;
#[cfg(feature = "webgl")]
pub use webgl::WebGlRenderer;
pub use image::{Image, ImageSize};
#[cfg(feature = "metal")]
pub use metal::{
    Adapter, DrawnFrame, GraphicsCardRenderer, GraphicsCardUnavailable, LONGEST_TEXTURE_SIDE,
    MetalTexture, NotDrawn, PreparationTimes, RendererPreparation, TextureLike,
};
#[cfg(any(
    feature = "vulkan",
    feature = "metal",
    feature = "graphite-vulkan",
    feature = "graphite-metal"
))]
pub use off_screen::{OffScreenDrawing, OffScreenFrameTimes};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
pub use surfaces::{SplitOntoSurfaces, SurfaceFault, SurfaceSplitter, UpperSurface};
#[cfg(feature = "graphite-vulkan")]
pub use vulkan::CardChoice;
#[cfg(feature = "vulkan")]
pub use vulkan::{
    ProgramsBuiltFromMemory, ProgramsInMemory, ProgramsInMemoryBound, ProgramsKeptInMemory,
};
#[cfg(feature = "vulkan")]
pub use warm_up::CompiledProgram;
