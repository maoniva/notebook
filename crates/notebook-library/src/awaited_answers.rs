use notebook_store::{
    BlocksRequest, FingerprintedTextLayoutEnvironment, NoteRequest, PlaceRequest,
};

/// What the reply to a request sent to storage is taken in as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwaitedAnswer {
    Opened,
    WindowPlace,
    Settings,
    IgnoredWords,
    Sidebars,
    Choices,
    LastInUse,
    Launch {
        blocks_before: u32,
        blocks_after: u32,
        environment: FingerprintedTextLayoutEnvironment,
    },
    Saved,
    DeletedNotes,
    WholeNote,
    Blocks(BlocksRequest),
    LoadedNote(NoteRequest),
    Around(PlaceRequest, NotesSinceSent),
    RemoteChange,
    Search(u64),
}

/// Whether notes moved in the note order since a read that crosses from note to note was sent, so that it walked an
/// order the library no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotesSinceSent {
    Unmoved,
    Moved,
}

impl AwaitedAnswer {
    pub const fn brings_blocks(&self) -> bool {
        match self {
            Self::Opened
            | Self::WindowPlace
            | Self::Settings
            | Self::IgnoredWords
            | Self::Sidebars
            | Self::Choices
            | Self::LastInUse
            | Self::Search(_)
            | Self::Saved
            | Self::DeletedNotes
            | Self::WholeNote
            | Self::RemoteChange => false,
            Self::Launch { .. } | Self::Blocks(_) | Self::LoadedNote(_) | Self::Around(..) => true,
        }
    }
}
