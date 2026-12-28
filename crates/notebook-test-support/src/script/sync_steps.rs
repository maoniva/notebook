use notebook_app::sync_status_name;
use notebook_sync_contract::SyncStatus;

use crate::script::recorded_storage::LibraryWrite;
use crate::script::scene::read_device_before_colon;
use crate::script::steps::{BlockName, InputStep, ReadStep, Step, block_name, read_step};
use crate::script::words::Values;
use crate::sync_harness::RoundEnd;

/// A step of a script of several devices, or about sync.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncStep {
    /// A round on one device, named, or on every device in turn until a turn changes nothing.
    Sync {
        device: Option<String>,
        end: RoundEnd,
    },
    /// The newest sync status the app was told, or none.
    ExpectSyncStatus(Option<SyncStatus>),
    /// Each status the device's engine told its app in its last round, in order.
    ExpectRoundStatuses(Vec<SyncStatus>),
    /// The scripted sync engine sends the app this status.
    EngineSendsStatus(SyncStatus),
    /// How many saves the app told the scripted sync engine of since the last such expectation.
    ExpectSavesTold(usize),
    /// Something done to the server of a script of several devices.
    Server(ServerStep),
    /// The writes the app sent storage since the last such expectation.
    ExpectLibraryWrites(Vec<LibraryWrite>),
    /// A remote change from a scripted sync engine that puts the text in the block.
    RemoteChangePutsText { block: BlockName, text: String },
    /// Every device's key store shares its library keys with every other's from now on, as when the person signs
    /// each device in to one account.
    KeysReachEveryDevice,
    /// How many libraries the server of a script of several devices holds, deleted ones left out.
    ExpectServerLibraries(usize),
    /// How many library keys the device's key store holds.
    ExpectLibraryKeys(usize),
    /// Every device is signed in to one library, the oldest any device was signed in to during the run.
    ExpectEveryDeviceOnTheOldestLibrary,
    /// The server deletes every library it holds, as the owner emptying it by hand would.
    ServerDeletesEveryLibrary,
    /// The server moves every library it holds to its next generation, as the owner resetting it by hand would.
    ServerStartsNextGenerations,
    /// The reply to the next pull any device sends is lost, whatever requests come before it.
    ServerLosesTheNextPullReply,
    /// A round on every device in turn, twice over, changes nothing.
    ExpectSyncsTwiceWithNothingNew,
    /// Every device's library file holds the same notebooks, notes, blocks, synced values of settings and ignored
    /// words.
    ExpectSameRows,
    /// Every note outside Recently Deleted holds a block, in every device's library file.
    ExpectLiveNotesHoldBlocks,
    /// The order keys of each note's blocks, and the notebooks' names, are unique in every device's library file.
    ExpectUniqueOrderKeysAndNotebookNames,
    /// Every device's library file holds the text in a block of a note outside Recently Deleted.
    ExpectTextInLiveNote(String),
    /// Every device's library file holds the word among its ignored words.
    ExpectWordIgnored(String),
}

/// What a step does to the server of a script of several devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerStep {
    /// The reply to the next request is lost after the server has done its work, as a dropped connection loses it.
    LosesTheNextReply,
    /// The library holds as many bytes as the quota allows, so a push that adds any is refused.
    IsFull,
    /// The library is counted as holding no bytes, so pushes fit again.
    HasRoom,
    /// The server's clock is this many days after the harness's start, so that a push then forgets the deletions
    /// older than the tombstones are kept.
    ClockDaysOn(u32),
}

const SYNC_STATUSES: &[(&str, SyncStatus)] = &[
    sync_status_named(SyncStatus::UpToDate),
    sync_status_named(SyncStatus::Syncing),
    sync_status_named(SyncStatus::Offline),
    sync_status_named(SyncStatus::Unavailable),
    sync_status_named(SyncStatus::SomeUnreadable),
    sync_status_named(SyncStatus::NewerFormat),
];

fn sync_status_choices(and: &str) -> String {
    let names: Vec<&str> = SYNC_STATUSES.iter().map(|(name, _)| *name).collect();
    format!("a sync status: {}{and}", names.join(", "))
}

const fn sync_status_named(status: SyncStatus) -> (&'static str, SyncStatus) {
    (sync_status_name(status), status)
}

pub const SYNC_STEPS: &[(&str, ReadStep)] = &[
    ("sync all", |_| {
        Ok(Step::Sync(SyncStep::Sync {
            device: None,
            end: RoundEnd::AtRest,
        }))
    }),
    ("sync", read_sync),
    ("on", read_on),
    ("expect sync status", read_expect_sync_status),
    (
        "expect sync statuses told in the last round",
        read_expect_round_statuses,
    ),
    ("sync engine sends status", |values| {
        Ok(Step::Sync(SyncStep::EngineSendsStatus(
            values.one_of(&sync_status_choices(""), SYNC_STATUSES)?,
        )))
    }),
    ("expect saves told to the sync engine", |values| {
        Ok(Step::Sync(SyncStep::ExpectSavesTold(count(values)?)))
    }),
    ("server loses the next reply", |_| {
        Ok(Step::Sync(SyncStep::Server(ServerStep::LosesTheNextReply)))
    }),
    ("server is full", |_| {
        Ok(Step::Sync(SyncStep::Server(ServerStep::IsFull)))
    }),
    ("server has room", |_| {
        Ok(Step::Sync(SyncStep::Server(ServerStep::HasRoom)))
    }),
    ("expect library writes", read_expect_library_writes),
    ("library keys reach every device", |_| {
        Ok(Step::Sync(SyncStep::KeysReachEveryDevice))
    }),
    ("expect libraries on the server", |values| {
        Ok(Step::Sync(SyncStep::ExpectServerLibraries(count(values)?)))
    }),
    ("expect every device on the oldest library", |_| {
        Ok(Step::Sync(SyncStep::ExpectEveryDeviceOnTheOldestLibrary))
    }),
    ("server deletes every library", |_| {
        Ok(Step::Sync(SyncStep::ServerDeletesEveryLibrary))
    }),
    ("server loses the reply to the next pull", |_| {
        Ok(Step::Sync(SyncStep::ServerLosesTheNextPullReply))
    }),
    ("server starts the next generation of every library", |_| {
        Ok(Step::Sync(SyncStep::ServerStartsNextGenerations))
    }),
    ("server clock is", |values| {
        let days = count(values)?;
        values.exactly("days")?;
        values.exactly("on")?;
        let days = u32::try_from(days).map_err(|_too_many| "too many days".to_owned())?;
        Ok(Step::Sync(SyncStep::Server(ServerStep::ClockDaysOn(days))))
    }),
    ("expect every device syncs twice with nothing new", |_| {
        Ok(Step::Sync(SyncStep::ExpectSyncsTwiceWithNothingNew))
    }),
    ("expect every library holds the same rows", |_| {
        Ok(Step::Sync(SyncStep::ExpectSameRows))
    }),
    ("expect every live note holds a block", |_| {
        Ok(Step::Sync(SyncStep::ExpectLiveNotesHoldBlocks))
    }),
    ("expect unique order keys and notebook names", |_| {
        Ok(Step::Sync(SyncStep::ExpectUniqueOrderKeysAndNotebookNames))
    }),
    ("expect every library holds text", |values| {
        let text = values.word("the text, in quotes")?.text.clone();
        for word in ["in", "a", "live", "note"] {
            values.exactly(word)?;
        }
        Ok(Step::Sync(SyncStep::ExpectTextInLiveNote(text)))
    }),
    ("expect every library ignores", |values| {
        let word = values.word("the word, in quotes")?.text.clone();
        Ok(Step::Sync(SyncStep::ExpectWordIgnored(word)))
    }),
    ("expect library keys", |values| {
        Ok(Step::Sync(SyncStep::ExpectLibraryKeys(count(values)?)))
    }),
    ("remote change puts", |values| {
        let block = block_name(values)?;
        values.exactly("text")?;
        let text = values.word("the block's text, in quotes")?.text.clone();
        Ok(Step::Sync(SyncStep::RemoteChangePutsText { block, text }))
    }),
];

fn count(values: &mut Values) -> Result<usize, String> {
    let word = values.word("a count")?;
    word.text
        .parse()
        .map_err(|_not_a_count| format!("expected a count, but found {}", word.text))
}

fn read_expect_sync_status(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Sync(SyncStep::ExpectSyncStatus(None)));
    }
    Ok(Step::Sync(SyncStep::ExpectSyncStatus(Some(
        values.one_of(&sync_status_choices(", or none"), SYNC_STATUSES)?,
    ))))
}

fn read_expect_round_statuses(values: &mut Values) -> Result<Step, String> {
    let mut statuses = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Sync(SyncStep::ExpectRoundStatuses(statuses)));
    }
    loop {
        statuses.push(values.one_of(&sync_status_choices(""), SYNC_STATUSES)?);
        if values.rest_is_empty() {
            return Ok(Step::Sync(SyncStep::ExpectRoundStatuses(statuses)));
        }
        values.exactly(",")?;
    }
}

fn read_sync(values: &mut Values) -> Result<Step, String> {
    let device = values.word("a device's name")?.text.clone();
    let end = if values.rest_is_empty() {
        RoundEnd::AtRest
    } else if values.next_is("with") {
        for word in ["with", "each", "request", "taking"] {
            values.exactly(word)?;
        }
        let milliseconds = values.number("a number of milliseconds")?;
        values.exactly("ms")?;
        RoundEnd::AtRestWithRequestsTaking(milliseconds)
    } else if values.next_is("losing") {
        for word in ["losing", "its", "push", "reply"] {
            values.exactly(word)?;
        }
        RoundEnd::AtRestLosingThePushReply
    } else {
        for word in ["and", "crash", "before", "its", "bases", "are", "stored"] {
            values.exactly(word)?;
        }
        RoundEnd::CrashBeforeBasesAreStored
    };
    Ok(Step::Sync(SyncStep::Sync {
        device: Some(device),
        end,
    }))
}

fn read_on(values: &mut Values) -> Result<Step, String> {
    let device = read_device_before_colon(values)?;
    let rest = values.rest();
    let step = read_step(rest)
        .unwrap_or_else(|| Err("the words after the device are not a step".to_owned()))?;
    if holds_a_time_zone_step(&step) {
        return Err(
            "the time zone is every device's, so its step names no device, as in \"time zone Asia/Tokyo\""
                .to_owned(),
        );
    }
    Ok(Step::On {
        device,
        step: Box::new(step),
    })
}

fn holds_a_time_zone_step(step: &Step) -> bool {
    match step {
        Step::Input(InputStep::TimeZone(_)) => true,
        Step::RepeatUntilNoFrame(steps) | Step::RepeatRounds(_, steps) => {
            steps.iter().any(holds_a_time_zone_step)
        }
        Step::On { step, .. } => holds_a_time_zone_step(step),
        _ => false,
    }
}

fn read_expect_library_writes(values: &mut Values) -> Result<Step, String> {
    let mut writes = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Sync(SyncStep::ExpectLibraryWrites(writes)));
    }
    loop {
        if values.next_is("save") {
            values.exactly("save")?;
            writes.push(LibraryWrite::Save);
        } else {
            for word in ["remote", "change", "writing"] {
                values.exactly(word)?;
            }
            let written = values.number("how many items it wrote")?;
            values.exactly("refusing")?;
            let refused = values.number("how many items it refused")?;
            writes.push(LibraryWrite::RemoteChange { written, refused });
        }
        if !values.next_is(",") {
            return Ok(Step::Sync(SyncStep::ExpectLibraryWrites(writes)));
        }
        values.exactly(",")?;
    }
}
