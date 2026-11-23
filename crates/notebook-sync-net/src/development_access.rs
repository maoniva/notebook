use std::fmt;
use std::path::Path;

use notebook_sync::SyncAccess;
use sync_protocol::{
    LibraryId, LibraryKey, SessionToken, SignedIn, Writer, decode_base64url, encode_base64url,
};

/// The environment variable that names a file of [`DevelopmentAccess`], which a program syncs with until it can
/// join a library itself.
pub const ACCESS_FILE_VARIABLE: &str = "NOTEBOOK_SYNC_ACCESS";

/// What a device needs to sync, given to a program by a developer or a test in a file: the library, the session's
/// token, the library key and the name the device writes as.
///
/// The file holds one `name value` line for each: `library`, `token`, `library-key` (16 bytes in base64url) and
/// `writer`. It stands in for joining a library and signing in, which the engine does not do yet.
#[derive(Clone, PartialEq, Eq)]
pub struct DevelopmentAccess {
    /// The library and the session's token.
    pub signed: SignedIn,
    /// The library key.
    pub library_key: LibraryKey,
    /// The name the device writes records as.
    pub writer: Writer,
}

impl fmt::Debug for DevelopmentAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DevelopmentAccess")
            .field("library", &self.signed.library)
            .field("writer", &self.writer)
            .finish_non_exhaustive()
    }
}

/// Why a file of [`DevelopmentAccess`] cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessRefused(pub String);

impl fmt::Display for AccessRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AccessRefused {}

impl DevelopmentAccess {
    /// The access `text` holds.
    ///
    /// # Errors
    ///
    /// Names the line that is missing or does not read.
    pub fn parse(text: &str) -> Result<Self, AccessRefused> {
        let line = |name: &str| {
            text.lines()
                .find_map(|line| line.trim().strip_prefix(name)?.strip_prefix(' '))
                .map(str::trim)
                .ok_or_else(|| AccessRefused(format!("the access has no line `{name}`")))
        };
        let unreadable = |name: &str| AccessRefused(format!("the access's `{name}` does not read"));
        let library = LibraryId::parse(line("library")?).ok_or_else(|| unreadable("library"))?;
        let token = SessionToken::parse(line("token")?).ok_or_else(|| unreadable("token"))?;
        let library_key = decode_base64url(line("library-key")?)
            .and_then(|bytes| <[u8; 16]>::try_from(bytes).ok())
            .map(LibraryKey::new)
            .ok_or_else(|| unreadable("library-key"))?;
        let writer = Writer::parse(line("writer")?).ok_or_else(|| unreadable("writer"))?;
        Ok(Self {
            signed: SignedIn { library, token },
            library_key,
            writer,
        })
    }

    /// The access in the file at `path`.
    ///
    /// # Errors
    ///
    /// Says why the file cannot be read, or what in it does not read.
    pub fn read(path: &Path) -> Result<Self, AccessRefused> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            AccessRefused(format!(
                "the access file {} cannot be read: {error}",
                path.display()
            ))
        })?;
        Self::parse(&text)
    }

    /// The access as its file holds it.
    #[must_use]
    pub fn to_text(&self) -> String {
        format!(
            "library {}\ntoken {}\nlibrary-key {}\nwriter {}\n",
            self.signed.library.to_text(),
            self.signed.token.to_text(),
            encode_base64url(self.library_key.bytes()),
            self.writer.as_str()
        )
    }

    /// What the engine syncs with.
    #[must_use]
    pub fn sync_access(&self) -> SyncAccess {
        SyncAccess::new(self.signed, &self.library_key, self.writer.clone())
    }
}
