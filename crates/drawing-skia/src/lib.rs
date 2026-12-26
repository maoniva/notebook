//! Draws a display list with Skia, behind the seam [`drawing::FrameRenderer`]: onto an [`Image`] in memory with
//! Skia's processor target, with [`ProcessorRenderer`], for tests and for the Linux host's frames drawn again on the
//! processor that `NOTEBOOK_PROCESSOR_FRAME` asks for. Glyphs are drawn by Skia's font machinery from the
//! glyph ids and places the display list gives, unhinted. A platform view slot draws nothing: a host that lays views
//! of the platform's draws the stretches of the list between its slots
//! ([`drawing::DisplayList::split_at_slots`]) one by one, and one that lays none draws the whole list. A graphics card renderer warms up
//! (`FrameRenderer::warm_up`) by drawing a display list off the screen onto a texture made as its target is.
//!
//! With the feature `vulkan`, [`GraphicsCardRenderer`] draws with Skia's Ganesh engine on Vulkan, through `ash`, onto
//! a swapchain of our own on a window or onto a surface off the screen, on a graphics card or on the software driver
//! with the same code. With the feature `metal`, [`GraphicsCardRenderer`] draws with Ganesh on Metal onto Metal
//! textures, with glyphs by Core Text, and the crate links Foundation and CoreGraphics, which Skia's Metal code calls
//! and skia-bindings names only for macOS. The two features name the same types, and a build turns on one of them.
//!
//! [`ProcessorRenderer`] and [`GraphicsCardRenderer`] can keep the display list's layer groups as images and
//! compose each frame from them, which [`LayerGroupDrawing`] switches on; [`FrameLayers`] says what is kept. Until it is
//! switched on, every layer group is drawn as the plain group with the same items. The graphics card's kept
//! images live in Skia's context, so a swapchain made again and a layer's next drawable keep them.
//!
//! With `vulkan` or `metal`, or with `graphite-vulkan` or `graphite-metal` in their place, [`OffScreenDrawing`] draws into a
//! texture off the screen with the build's engine and times the main thread and the graphics card apart: the drawing
//! of the Graphite comparison. No prebuilt file of Skia holds Ganesh and Graphite together, so a build has one.

mod display_list_drawing;
mod frame_drawing;
mod frame_layers;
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
mod typefaces;
#[cfg(feature = "vulkan-device")]
mod vulkan;
#[cfg(any(feature = "vulkan", feature = "metal"))]
mod warm_up;

pub use frame_layers::{
    BandLength, FrameLayerDrawing, FrameLayers, KeptImageName, LayerGroupDrawing, MemoryLimit,
};
#[cfg(feature = "vulkan")]
pub use graphics_card::{
    Card, CardChoice, FRAMES_MADE_AGAIN_BEFORE_GIVING_UP, FRAMES_REFUSED_BEFORE_GIVING_UP,
    GraphicsCardRenderer, GraphicsCardSurface, GraphicsCardUnavailable, NotPresented,
    NotPresentedInARow, PreparationTimes, RendererPreparation, RendererSettings, SwapchainStatus,
    WindowHandles,
};
pub use image::{Image, ImageSize};
#[cfg(feature = "metal")]
pub use metal::{
    Adapter, CommandWatcher, DrawnFrame, GraphicsCardRenderer, GraphicsCardUnavailable,
    LONGEST_TEXTURE_SIDE, MetalTexture, NotDrawn, PreparationTimes, RendererPreparation,
    TextureLike,
};
#[cfg(any(
    feature = "vulkan",
    feature = "metal",
    feature = "graphite-vulkan",
    feature = "graphite-metal"
))]
pub use off_screen::{OffScreenDrawing, OffScreenFrameTimes};
pub use processor::{ImageNotDrawable, ProcessorRenderer};
#[cfg(feature = "graphite-vulkan")]
pub use vulkan::CardChoice;
#[cfg(feature = "vulkan")]
pub use vulkan::{
    ProgramsBuiltFromMemory, ProgramsInMemory, ProgramsInMemoryBound, ProgramsKeptInMemory,
};
#[cfg(feature = "vulkan")]
pub use warm_up::CompiledProgram;
