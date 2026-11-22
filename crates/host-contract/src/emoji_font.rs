use std::path::PathBuf;

/// The platform's colour emoji font, which a program hands the app when it makes it, and how the platform's text
/// system sizes its glyphs beside text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiFont {
    /// The font file, opened by name: the system's fonts are never scanned for it.
    pub file: PathBuf,
    /// How the platform's text system sizes the font's glyphs beside text.
    pub sizing: EmojiFontSizing,
}

/// How a platform's text system sizes the glyphs of its emoji font beside text of a given size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EmojiFontSizing {
    /// At the text's size, each as wide as the font says, as Linux's text systems draw Noto Color Emoji.
    TextSize,
    /// As Core Text draws Apple Color Emoji on macOS and iOS: larger than small text, spaced by the font's tracking
    /// table and a whole number of points wide.
    CoreText,
}
