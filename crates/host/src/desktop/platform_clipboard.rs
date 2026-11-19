use std::fmt;

use host_contract::{ClipboardContent, ServiceFailure};

/// A clipboard the desktop host answers the app's clipboard requests from, as the contract's host services say.
pub trait PlatformClipboard: fmt::Debug {
    /// Puts every representation of `content` on the clipboard.
    ///
    /// # Errors
    ///
    /// Returns why the clipboard took nothing.
    fn write(&mut self, content: &ClipboardContent) -> Result<(), ServiceFailure>;

    /// The representations the clipboard holds of `formats`, in that order, and no others.
    ///
    /// # Errors
    ///
    /// Returns why the clipboard could not be read.
    fn read(&mut self, formats: &[String]) -> Result<ClipboardContent, ServiceFailure>;
}
