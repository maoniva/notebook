use std::fmt;

use notebook_model::{
    Block, BlockId, BlockParts, Formats, Id, IgnoredWords, Indent, Kind, LONGEST_SETTINGS_PLATFORM,
    NoteBlock, NoteId, NotebookId, OrderKey, SettingValue, Span, SyncedEntry, SyncedSettings,
    TextOffset, Time, is_readable_settings_platform, notebook_name,
};
use notebook_store::{Content, ContentId, NoteToPut, NotebookToPut, SyncedNotebook};

const FIRST_PAYLOAD_FORMAT: u8 = 1;
const DASH_PAYLOAD_FORMAT: u8 = 2;
const SETTINGS_PAYLOAD_FORMAT: u8 = 3;
const IGNORED_WORDS_PAYLOAD_FORMAT: u8 = 4;

/// The newest payload format this client writes and reads, in a payload's first byte.
///
/// Each payload is written in the oldest format that holds its content, so that an older build still reads all it can:
/// the library's ignored words in format 4, its settings and a notebook that holds a synced value in format 3, a block that is a dash in format 2,
/// and everything else in format 1.
pub const NEWEST_PAYLOAD_FORMAT: u8 = IGNORED_WORDS_PAYLOAD_FORMAT;

const WRITTEN_IS_SET: u8 = 1;
const DELETED_IS_SET: u8 = 2;
const SPAN_RECORD_BYTES: usize = 9;
const LONGEST_SETTING_NAME: usize = 64;
const NO_VALUE: u8 = 0;
const NUMBER_VALUE: u8 = 1;
const TEXT_VALUE: u8 = 2;

/// Why a payload cannot be taken in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PayloadProblem {
    /// It is written in a newer payload format than this client's, which is in its first byte.
    NewerFormat(u8),
    /// It breaks a rule of the payload format or of a value it holds.
    Unreadable(String),
}

impl fmt::Display for PayloadProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerFormat(format) => write!(
                f,
                "the payload is in format {format}, newer than format {NEWEST_PAYLOAD_FORMAT}"
            ),
            Self::Unreadable(reason) => write!(f, "the payload cannot be read: {reason}"),
        }
    }
}

impl std::error::Error for PayloadProblem {}

fn payload_format_of(content: &Content) -> u8 {
    match content {
        Content::Block(note_block) if note_block.block.kind() == Kind::Dash => DASH_PAYLOAD_FORMAT,
        Content::Notebook(notebook) if !notebook.settings.entries().is_empty() => {
            SETTINGS_PAYLOAD_FORMAT
        }
        Content::LibrarySettings(_) => SETTINGS_PAYLOAD_FORMAT,
        Content::IgnoredWords(_) => IGNORED_WORDS_PAYLOAD_FORMAT,
        _ => FIRST_PAYLOAD_FORMAT,
    }
}

/// The payload of `content`: its fields in a fixed order, so the same content gives the same bytes every time.
#[must_use]
pub fn payload(content: &Content) -> Vec<u8> {
    let mut bytes = vec![payload_format_of(content)];
    match content {
        Content::Notebook(SyncedNotebook { notebook, settings }) => {
            bytes.extend_from_slice(&notebook.created.unix_millis().to_le_bytes());
            put_text(&mut bytes, &notebook.name);
            if !settings.entries().is_empty() {
                put_settings(&mut bytes, settings);
            }
        }
        Content::Note(note) => {
            bytes.extend_from_slice(&note.notebook.id().to_bytes());
            bytes.extend_from_slice(&note.created.unix_millis().to_le_bytes());
            bytes.extend_from_slice(&note.modified.unix_millis().to_le_bytes());
            let written_flag = if note.written.is_some() {
                WRITTEN_IS_SET
            } else {
                0
            };
            let deleted_flag = if note.deleted.is_some() {
                DELETED_IS_SET
            } else {
                0
            };
            bytes.push(written_flag | deleted_flag);
            if let Some(day) = note.written {
                bytes.extend_from_slice(&day.to_le_bytes());
            }
            if let Some(deleted) = note.deleted {
                bytes.extend_from_slice(&deleted.unix_millis().to_le_bytes());
            }
        }
        Content::Block(note_block) => put_block(&mut bytes, note_block),
        Content::LibrarySettings(settings) => put_settings(&mut bytes, settings),
        Content::IgnoredWords(words) => put_ignored_words(&mut bytes, words),
    }
    bytes
}

fn put_block(bytes: &mut Vec<u8>, note_block: &NoteBlock) {
    let block = &note_block.block;
    bytes.extend_from_slice(&note_block.note.id().to_bytes());
    let (kind, flags) = block.kind().stored_numbers();
    bytes.extend_from_slice(&[kind, flags, block.indent().get()]);
    let order_key = block.order_key().as_bytes();
    let key_length = u16::try_from(order_key.len()).expect("an order key is shorter than 64 KB");
    bytes.extend_from_slice(&key_length.to_le_bytes());
    bytes.extend_from_slice(order_key);
    put_text(bytes, block.text());
    let spans_length = u32::try_from(block.spans().len() * SPAN_RECORD_BYTES)
        .expect("a block's spans are shorter than 4 GB");
    bytes.extend_from_slice(&spans_length.to_le_bytes());
    for span in block.spans() {
        bytes.extend_from_slice(&offset_bytes(span.start));
        bytes.extend_from_slice(&offset_bytes(span.end));
        bytes.push(span.formats.bits());
    }
}

fn put_settings(bytes: &mut Vec<u8>, settings: &SyncedSettings) {
    let count = u16::try_from(settings.entries().len()).expect("a holder has under 65,536 values");
    bytes.extend_from_slice(&count.to_le_bytes());
    for entry in settings.entries() {
        put_name(bytes, &entry.setting);
        put_name(bytes, &entry.platform);
        bytes.extend_from_slice(&entry.changed.unix_millis().to_le_bytes());
        match &entry.value {
            None => bytes.push(NO_VALUE),
            Some(SettingValue::Number(number)) => {
                bytes.push(NUMBER_VALUE);
                bytes.extend_from_slice(&number.to_le_bytes());
            }
            Some(SettingValue::Text(text)) => {
                bytes.push(TEXT_VALUE);
                put_text(bytes, text);
            }
        }
    }
}

fn put_ignored_words(bytes: &mut Vec<u8>, words: &IgnoredWords) {
    let count = u32::try_from(words.iter().len()).expect("under 4 billion words are ignored");
    bytes.extend_from_slice(&count.to_le_bytes());
    for word in words.iter() {
        put_text(bytes, word);
    }
}

fn put_name(bytes: &mut Vec<u8>, name: &str) {
    bytes.push(u8::try_from(name.len()).expect("a setting's and a platform's name are short"));
    bytes.extend_from_slice(name.as_bytes());
}

fn put_text(bytes: &mut Vec<u8>, text: &str) {
    let length = u32::try_from(text.len()).expect("a text is shorter than 4 GB");
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

fn offset_bytes(offset: TextOffset) -> [u8; 4] {
    u32::try_from(offset.get())
        .expect("a block's text is shorter than 4 GB")
        .to_le_bytes()
}

/// What `payload` holds of `id`: a notebook, a note, a block, the library's settings or its ignored words.
///
/// # Errors
///
/// Returns [`PayloadProblem::NewerFormat`] for a payload in a newer format, and [`PayloadProblem::Unreadable`] for
/// one that breaks any rule of the format or of the values it holds, or has bytes left over.
pub fn content_from_payload(id: ContentId, payload: &[u8]) -> Result<Content, PayloadProblem> {
    let mut reader = Reader { rest: payload };
    let format = reader.byte()?;
    match format {
        FIRST_PAYLOAD_FORMAT..=NEWEST_PAYLOAD_FORMAT => {}
        0 => return Err(unreadable("format 0 is not a payload format")),
        newer => return Err(PayloadProblem::NewerFormat(newer)),
    }
    let content = match id {
        ContentId::Notebook(notebook) => read_notebook(&mut reader, notebook, format)?,
        ContentId::Note(note) => read_note(&mut reader, note)?,
        ContentId::Block(block) => read_block(&mut reader, block)?,
        ContentId::LibrarySettings => Content::LibrarySettings(read_settings(&mut reader)?),
        ContentId::IgnoredWords => Content::IgnoredWords(read_ignored_words(&mut reader)?),
    };
    if !reader.rest.is_empty() {
        return Err(unreadable("bytes follow the last field"));
    }
    if payload_format_of(&content) != format {
        return Err(unreadable(format!(
            "format {format} is not the one its content is written in"
        )));
    }
    Ok(content)
}

fn unreadable(reason: impl Into<String>) -> PayloadProblem {
    PayloadProblem::Unreadable(reason.into())
}

fn read_notebook(
    reader: &mut Reader<'_>,
    id: NotebookId,
    format: u8,
) -> Result<Content, PayloadProblem> {
    let created = reader.time()?;
    let name = reader.text()?;
    if notebook_name(&name, []).ok().as_deref() != Some(&name) {
        return Err(unreadable(
            "a notebook's name is empty or has whitespace around it",
        ));
    }
    let settings = if format == SETTINGS_PAYLOAD_FORMAT {
        read_settings(reader)?
    } else {
        SyncedSettings::default()
    };
    Ok(Content::Notebook(SyncedNotebook {
        notebook: NotebookToPut { id, name, created },
        settings,
    }))
}

fn read_settings(reader: &mut Reader<'_>) -> Result<SyncedSettings, PayloadProblem> {
    let count = u16::from_le_bytes(reader.array()?);
    let mut entries: Vec<SyncedEntry> = Vec::new();
    for _ in 0..count {
        let entry = read_entry(reader)?;
        let in_order = entries.last().is_none_or(|last| {
            (last.setting.as_bytes(), last.platform.as_bytes())
                < (entry.setting.as_bytes(), entry.platform.as_bytes())
        });
        if !in_order {
            return Err(unreadable("the settings are not in order, each once"));
        }
        entries.push(entry);
    }
    Ok(SyncedSettings::from_entries(entries))
}

fn read_ignored_words(reader: &mut Reader<'_>) -> Result<IgnoredWords, PayloadProblem> {
    let count = u32::from_le_bytes(reader.array()?);
    let mut words = IgnoredWords::default();
    let mut last = String::new();
    for _ in 0..count {
        let word = reader.text()?;
        if word <= last {
            return Err(unreadable(
                "the ignored words are not in order, each once and none empty",
            ));
        }
        words.ignore(&word);
        last = word;
    }
    Ok(words)
}

fn read_entry(reader: &mut Reader<'_>) -> Result<SyncedEntry, PayloadProblem> {
    let setting = reader.name(LONGEST_SETTING_NAME)?;
    if !(setting.bytes()).all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_'))
        || setting.is_empty()
    {
        return Err(unreadable(
            "a setting's name is empty or holds another character",
        ));
    }
    let platform = reader.name(LONGEST_SETTINGS_PLATFORM)?;
    if !is_readable_settings_platform(&platform) {
        return Err(unreadable("a settings platform holds another character"));
    }
    Ok(SyncedEntry {
        setting,
        platform,
        changed: reader.time()?,
        value: match reader.byte()? {
            NO_VALUE => None,
            NUMBER_VALUE => Some(SettingValue::Number(i64::from_le_bytes(reader.array()?))),
            TEXT_VALUE => Some(SettingValue::Text(reader.text()?)),
            other => return Err(unreadable(format!("a setting's value of kind {other}"))),
        },
    })
}

fn read_note(reader: &mut Reader<'_>, id: NoteId) -> Result<Content, PayloadProblem> {
    let notebook = NotebookId::new(reader.id()?);
    let created = reader.time()?;
    let modified = reader.time()?;
    let flags = reader.byte()?;
    if flags & !(WRITTEN_IS_SET | DELETED_IS_SET) != 0 {
        return Err(unreadable(format!(
            "a note's flags {flags} name an unknown bit"
        )));
    }
    let written = if flags & WRITTEN_IS_SET == 0 {
        None
    } else {
        Some(i32::from_le_bytes(reader.array()?))
    };
    let deleted = if flags & DELETED_IS_SET == 0 {
        None
    } else {
        Some(reader.time()?)
    };
    Ok(Content::Note(NoteToPut {
        id,
        notebook,
        created,
        modified,
        written,
        deleted,
    }))
}

fn read_block(reader: &mut Reader<'_>, id: BlockId) -> Result<Content, PayloadProblem> {
    let note = NoteId::new(reader.id()?);
    let [kind, flags, indent] = reader.array()?;
    let kind = Kind::from_stored_numbers(kind, flags)
        .ok_or_else(|| unreadable(format!("kind {kind} with flags {flags}")))?;
    let indent = Indent::new(indent).map_err(|error| unreadable(error.to_string()))?;
    let key_length = usize::from(u16::from_le_bytes(reader.array()?));
    let order_key = OrderKey::from_bytes(reader.take(key_length)?.to_vec())
        .map_err(|error| unreadable(error.to_string()))?;
    let text = reader.text()?;
    let spans_length = reader.length()?;
    let span_bytes = reader.take(spans_length)?;
    let (records, rest) = span_bytes.as_chunks::<SPAN_RECORD_BYTES>();
    if !rest.is_empty() {
        return Err(unreadable("the spans are not whole 9-byte records"));
    }
    let spans = records
        .iter()
        .map(|record| span_from_record(&text, record))
        .collect::<Result<Vec<_>, _>>()?;
    let block = Block::new(
        BlockParts {
            id,
            order_key,
            kind,
            indent,
            text,
            spans,
        }
        .with_older_line_breaks_as_spaces(),
    )
    .map_err(|error| unreadable(error.to_string()))?;
    Ok(Content::Block(NoteBlock { note, block }))
}

fn span_from_record(text: &str, record: &[u8; SPAN_RECORD_BYTES]) -> Result<Span, PayloadProblem> {
    let offset = |at: usize| {
        let number =
            u32::from_le_bytes([record[at], record[at + 1], record[at + 2], record[at + 3]]);
        let byte = usize::try_from(number).map_err(|error| unreadable(error.to_string()))?;
        TextOffset::new(text, byte).map_err(|error| unreadable(error.to_string()))
    };
    Ok(Span {
        start: offset(0)?,
        end: offset(4)?,
        formats: Formats::from_bits(record[8])
            .ok_or_else(|| unreadable("a span names an unknown format"))?,
    })
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], PayloadProblem> {
        if self.rest.len() < count {
            return Err(unreadable("the payload ends inside a field"));
        }
        let (taken, rest) = self.rest.split_at(count);
        self.rest = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], PayloadProblem> {
        let taken = self.take(N)?;
        Ok(taken.try_into().expect("taken is N bytes"))
    }

    fn byte(&mut self) -> Result<u8, PayloadProblem> {
        let [byte] = self.array()?;
        Ok(byte)
    }

    fn id(&mut self) -> Result<Id, PayloadProblem> {
        Ok(Id::from_bytes(self.array()?))
    }

    fn time(&mut self) -> Result<Time, PayloadProblem> {
        Ok(Time::from_unix_millis(i64::from_le_bytes(self.array()?)))
    }

    fn length(&mut self) -> Result<usize, PayloadProblem> {
        usize::try_from(u32::from_le_bytes(self.array()?))
            .map_err(|error| unreadable(error.to_string()))
    }

    fn name(&mut self, longest: usize) -> Result<String, PayloadProblem> {
        let length = usize::from(self.byte()?);
        if length > longest {
            return Err(unreadable(format!("a name is longer than {longest} bytes")));
        }
        self.text_of(length)
    }

    fn text(&mut self) -> Result<String, PayloadProblem> {
        let length = self.length()?;
        self.text_of(length)
    }

    fn text_of(&mut self, length: usize) -> Result<String, PayloadProblem> {
        let bytes = self.take(length)?;
        String::from_utf8(bytes.to_vec()).map_err(|error| unreadable(error.to_string()))
    }
}
