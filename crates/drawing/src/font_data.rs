use std::path::Path;
use std::sync::Arc;

/// The bytes of a font file, shared, and which font of the file to use.
///
/// When the bytes were mapped from a file, it names the file too, so that a platform's font machinery can open the
/// font from its file in place of a copy of its bytes.
///
/// Two values are equal when they share the same bytes, not merely equal bytes, so a renderer can keep what it
/// prepared for a font for as long as the font is in use.
#[derive(Clone)]
pub struct FontData {
    bytes: Arc<dyn AsRef<[u8]> + Send + Sync>,
    index: u32,
    file: Option<Arc<Path>>,
}

impl FontData {
    /// The font at `index` in the font file held in `bytes`. The index is 0 unless the file is a collection.
    #[must_use]
    pub fn new(bytes: Arc<dyn AsRef<[u8]> + Send + Sync>, index: u32) -> Self {
        Self {
            bytes,
            index,
            file: None,
        }
    }

    /// The same font, whose bytes are those of the file at `file`.
    #[must_use]
    pub fn mapped_from(mut self, file: Arc<Path>) -> Self {
        self.file = Some(file);
        self
    }

    /// The file the bytes were mapped from, when they were.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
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

    /// The bytes of the font's table tagged `tag`, such as `*b"head"`, or `None` when the font has no such table or
    /// the file is not a font.
    #[must_use]
    pub fn table(&self, tag: [u8; 4]) -> Option<&[u8]> {
        let file = self.bytes();
        let read_u32 = |at: usize| {
            let bytes = file.get(at..at + 4)?;
            usize::try_from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])).ok()
        };
        let font_start = if file.starts_with(b"ttcf") {
            read_u32(12 + 4 * usize::try_from(self.index).ok()?)?
        } else {
            0
        };
        let table_count = file
            .get(font_start + 4..font_start + 6)
            .map(|bytes| usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))?;
        (0..table_count).find_map(|table| {
            let record = font_start + 12 + 16 * table;
            if file.get(record..record + 4)? != tag {
                return None;
            }
            let offset = read_u32(record + 8)?;
            let length = read_u32(record + 12)?;
            file.get(offset..offset + length)
        })
    }
}

impl PartialEq for FontData {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(&self.bytes), Arc::as_ptr(&other.bytes))
            && self.index == other.index
    }
}

impl Eq for FontData {}

impl std::fmt::Debug for FontData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontData")
            .field("bytes", &self.bytes().len())
            .field("index", &self.index)
            .field("file", &self.file)
            .finish()
    }
}
