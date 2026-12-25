use std::error::Error;
use std::fmt;

use notebook_model::{
    BlockError, Formats, Fragment, FragmentBlock, FragmentError, Indent, IndentError, Kind, Span,
    TextOffset,
};

/// The name of the app's own clipboard format, which carries a fragment as [`fragment_bytes`] writes it.
pub const FRAGMENT_FORMAT: &str = "com.maoniva.notebook.fragment";

/// The name of the clipboard format that holds a copy's plain text, in UTF-8, without the note dates its plain text for
/// other apps holds.
pub const TEXT_WITHOUT_NOTE_DATES_FORMAT: &str = "com.maoniva.notebook.text-without-note-dates";

const VERSION: u8 = 1;

const KIND_BYTES: [(Kind, u8); 8] = [
    (Kind::Body, 0),
    (Kind::LargeHeading, 1),
    (Kind::SmallHeading, 2),
    (Kind::Bullet, 3),
    (Kind::Numbered, 4),
    (Kind::Checkbox { checked: false }, 5),
    (Kind::Checkbox { checked: true }, 6),
    (Kind::Dash, 7),
];

const fn kind_byte(kind: Kind) -> u8 {
    match kind {
        Kind::Body => 0,
        Kind::LargeHeading => 1,
        Kind::SmallHeading => 2,
        Kind::Bullet => 3,
        Kind::Numbered => 4,
        Kind::Checkbox { checked: false } => 5,
        Kind::Checkbox { checked: true } => 6,
        Kind::Dash => 7,
    }
}

/// Writes `fragment` in the app's own clipboard format, [`FRAGMENT_FORMAT`].
///
/// The bytes are the format's version, 1, then the number of blocks, then each block in order: its kind (body 0, large
/// heading 1, small heading 2, bullet 3, numbered 4, checkbox unchecked 5 and checked 6, dash 7), its indent, the
/// length of its text in bytes, its text in UTF-8, the number of its spans, and each span's start and end in bytes and
/// its formats as [`Formats::bits`]. Every count, length, start and end is four bytes, least significant first, and
/// every other value one byte.
#[must_use]
pub fn fragment_bytes(fragment: &Fragment) -> Vec<u8> {
    let mut bytes = vec![VERSION];
    push_number(&mut bytes, fragment.blocks().len());
    for block in fragment.blocks() {
        bytes.push(kind_byte(block.kind()));
        bytes.push(block.indent().get());
        push_number(&mut bytes, block.text().len());
        bytes.extend_from_slice(block.text().as_bytes());
        push_number(&mut bytes, block.spans().len());
        for span in block.spans() {
            push_number(&mut bytes, span.start.get());
            push_number(&mut bytes, span.end.get());
            bytes.push(span.formats.bits());
        }
    }
    bytes
}

fn push_number(bytes: &mut Vec<u8>, number: usize) {
    let number = u32::try_from(number).expect("a fragment's counts and lengths fit in four bytes");
    bytes.extend_from_slice(&number.to_le_bytes());
}

/// Why bytes hold no fragment in the app's own clipboard format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentBytesError {
    /// The bytes start with a version this app does not read.
    UnknownVersion(u8),
    /// The bytes end inside a value.
    EndsEarly,
    /// Bytes follow the last block.
    BytesAfterTheEnd,
    /// The bytes hold no block.
    NoBlocks,
    /// A block's kind is not one of the kinds.
    UnknownKind(u8),
    /// A block's indent is deeper than [`Indent::DEEPEST`].
    IndentOutOfRange(u8),
    /// A block's text is not UTF-8.
    TextNotUtf8,
    /// A span starts or ends past its block's text or inside one of its characters.
    OffTheText,
    /// A span's formats name a format that does not exist.
    UnknownFormats(u8),
    /// A block's text or spans could not make a block.
    Block(BlockError),
}

impl fmt::Display for FragmentBytesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownVersion(version) => write!(f, "fragment version {version} is not read"),
            Self::EndsEarly => f.write_str("the fragment's bytes end inside a value"),
            Self::BytesAfterTheEnd => f.write_str("bytes follow the fragment's last block"),
            Self::NoBlocks => f.write_str("the fragment holds no block"),
            Self::UnknownKind(kind) => write!(f, "{kind} names no kind"),
            Self::IndentOutOfRange(depth) => write!(f, "an indent is from 0 to 8, not {depth}"),
            Self::TextNotUtf8 => f.write_str("a block's text is not UTF-8"),
            Self::OffTheText => f.write_str("a span does not lie on its block's text"),
            Self::UnknownFormats(bits) => write!(f, "{bits} names no set of formats"),
            Self::Block(error) => error.fmt(f),
        }
    }
}

impl Error for FragmentBytesError {}

/// Reads a fragment from bytes in the app's own clipboard format, as [`fragment_bytes`] writes it.
///
/// # Errors
///
/// Returns why the bytes hold no fragment: another version, bytes that end early or run on, no block, or a block
/// whose kind, indent, text or spans no block could have.
pub fn fragment_from_bytes(bytes: &[u8]) -> Result<Fragment, FragmentBytesError> {
    let mut reader = Reader { bytes, place: 0 };
    let version = reader.byte()?;
    if version != VERSION {
        return Err(FragmentBytesError::UnknownVersion(version));
    }
    let count = reader.number()?;
    if count == 0 {
        return Err(FragmentBytesError::NoBlocks);
    }
    let mut blocks = Vec::with_capacity(count.min(bytes.len()));
    for _ in 0..count {
        blocks.push(reader.block()?);
    }
    if reader.place != bytes.len() {
        return Err(FragmentBytesError::BytesAfterTheEnd);
    }
    Fragment::new(blocks).map_err(|FragmentError::NoBlocks| FragmentBytesError::NoBlocks)
}

struct Reader<'a> {
    bytes: &'a [u8],
    place: usize,
}

impl<'a> Reader<'a> {
    fn taken(&mut self, length: usize) -> Result<&'a [u8], FragmentBytesError> {
        let end = self
            .place
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(FragmentBytesError::EndsEarly)?;
        let taken = &self.bytes[self.place..end];
        self.place = end;
        Ok(taken)
    }

    fn byte(&mut self) -> Result<u8, FragmentBytesError> {
        Ok(self.taken(1)?[0])
    }

    fn number(&mut self) -> Result<usize, FragmentBytesError> {
        let mut four = [0; 4];
        four.copy_from_slice(self.taken(4)?);
        usize::try_from(u32::from_le_bytes(four))
            .ok()
            .ok_or(FragmentBytesError::EndsEarly)
    }

    fn block(&mut self) -> Result<FragmentBlock, FragmentBytesError> {
        let kind_byte = self.byte()?;
        let kind = KIND_BYTES
            .iter()
            .find(|(_, byte)| *byte == kind_byte)
            .map(|(kind, _)| *kind)
            .ok_or(FragmentBytesError::UnknownKind(kind_byte))?;
        let depth = self.byte()?;
        let indent = Indent::new(depth).map_err(|IndentError::OutOfRange(depth)| {
            FragmentBytesError::IndentOutOfRange(depth)
        })?;
        let length = self.number()?;
        let text = std::str::from_utf8(self.taken(length)?)
            .ok()
            .ok_or(FragmentBytesError::TextNotUtf8)?
            .to_owned();
        let span_count = self.number()?;
        let mut spans = Vec::with_capacity(span_count.min(self.bytes.len()));
        for _ in 0..span_count {
            spans.push(self.span(&text)?);
        }
        FragmentBlock::new(kind, indent, text, spans).map_err(FragmentBytesError::Block)
    }

    fn span(&mut self, text: &str) -> Result<Span, FragmentBytesError> {
        let offset = |byte| {
            TextOffset::new(text, byte)
                .ok()
                .ok_or(FragmentBytesError::OffTheText)
        };
        let start = offset(self.number()?)?;
        let end = offset(self.number()?)?;
        let bits = self.byte()?;
        let formats = Formats::from_bits(bits).ok_or(FragmentBytesError::UnknownFormats(bits))?;
        Ok(Span {
            start,
            end,
            formats,
        })
    }
}
