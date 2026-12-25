use std::path::PathBuf;

/// The files of the platform's own font, which a program hands the app when it makes it, as it hands the emoji font.
///
/// The platform names them: the system's fonts are never scanned for them, and a host reads neither. The app opens
/// them when text is first set in the platform's font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemFontFiles {
    /// The upright font's file.
    pub upright: PathBuf,
    /// The italic font's file.
    pub italic: PathBuf,
}
