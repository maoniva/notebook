/// The name of plain text in UTF-8 among a clipboard's representations, which every host turns into its platform's
/// plain text.
pub const PLAIN_TEXT_FORMAT: &str = "text/plain;charset=utf-8";

/// What the clipboard holds, or what the app puts on it: the same content in one or more named formats.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClipboardContent {
    /// Each format the content is in, once each.
    pub representations: Vec<ClipboardRepresentation>,
}

impl ClipboardContent {
    /// The bytes of the representation named `format`, if the content is in that format.
    #[must_use]
    pub fn representation(&self, format: &str) -> Option<&[u8]> {
        self.representations
            .iter()
            .find(|representation| representation.format == format)
            .map(|representation| representation.bytes.as_slice())
    }

    /// The plain text representation, if there is one and it is UTF-8.
    #[must_use]
    pub fn plain_text(&self) -> Option<&str> {
        self.representation(PLAIN_TEXT_FORMAT)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
    }
}

/// The content of a clipboard in one format.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClipboardRepresentation {
    /// The format's name: [`PLAIN_TEXT_FORMAT`], another MIME type, or an app's own name such as
    /// `com.example.app.fragment`.
    pub format: String,
    /// The content in that format.
    pub bytes: Vec<u8>,
}

impl ClipboardRepresentation {
    /// Plain text, as [`PLAIN_TEXT_FORMAT`].
    #[must_use]
    pub fn plain_text(text: &str) -> Self {
        Self {
            format: PLAIN_TEXT_FORMAT.to_owned(),
            bytes: text.as_bytes().to_vec(),
        }
    }
}
