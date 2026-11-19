use std::sync::Arc;

/// The bytes of a font file, shared, and which font of the file to use.
///
/// Two values are equal when they share the same bytes, not merely equal bytes, so a renderer can keep what it
/// prepared for a font for as long as the font is in use.
#[derive(Clone)]
pub struct FontData {
    bytes: Arc<dyn AsRef<[u8]> + Send + Sync>,
    index: u32,
}

impl FontData {
    /// The font at `index` in the font file held in `bytes`. The index is 0 unless the file is a collection.
    #[must_use]
    pub fn new(bytes: Arc<dyn AsRef<[u8]> + Send + Sync>, index: u32) -> Self {
        Self { bytes, index }
    }

    /// The bytes of the font file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        (*self.bytes).as_ref()
    }

    /// The bytes of the font file, shared.
    #[must_use]
    pub fn shared_bytes(&self) -> &Arc<dyn AsRef<[u8]> + Send + Sync> {
        &self.bytes
    }

    /// Which font of the file to use.
    #[must_use]
    pub const fn index(&self) -> u32 {
        self.index
    }
}

impl PartialEq for FontData {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.bytes), Arc::as_ptr(&other.bytes)) && self.index == other.index
    }
}

impl Eq for FontData {}

impl std::fmt::Debug for FontData {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FontData")
            .field("bytes", &self.bytes().len())
            .field("index", &self.index)
            .finish()
    }
}
