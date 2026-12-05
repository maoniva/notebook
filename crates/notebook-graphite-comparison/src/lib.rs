//! The Graphite comparison off the screen (`docs/open-questions/0013-graphite.md`): opens a library on the test host
//! as a desktop window of 1200 by 900 and as an iPhone screen of 393 by 852 points at a scale of 3, takes the app's
//! real frame of each, and draws it into a texture with the engine the build turns on, Ganesh with the feature
//! `vulkan` or `metal` and Graphite with `graphite-vulkan` or `graphite-metal`. For each view it times making the
//! engine's context, the first frame, and then the main thread, the graphics card and the whole of each later frame.
//!
//! Without one of those features the crate is empty, so that no build of the workspace builds it.

#[cfg(feature = "engine")]
mod comparison;
#[cfg(feature = "engine")]
mod real_frame;

#[cfg(feature = "engine")]
pub use comparison::{compare_engine, compare_engine_on_starter_library};
