//! Puts the parts together and implements the app side of the host contract.
//!
//! [`NotebookApp`] opens a library through the storage thread it is given, lays out the blocks near the viewport,
//! places them in a notebook view and draws the viewport when the host asks for a frame. Scrolling input moves the
//! viewport offset, and the blocks it brings near the viewport are read from storage before they are drawn.

mod notebook_app;
mod pixels;
mod settings;

pub use notebook_app::NotebookApp;
