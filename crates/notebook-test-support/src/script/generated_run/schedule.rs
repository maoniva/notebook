use crate::random::SeededNumbers;

/// What a person, the network or the server does in one entry of a generated schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Type,
    Return,
    Backspace,
    MoveCaret,
    MoveBlock,
    NewNote,
    OpenNote,
    MoveNoteToRecentlyDeleted,
    Restore,
    DeleteForGood,
    RenameNotebook,
    MakeNotebook,
    SwitchNotebook,
    Save,
    Sync,
    SyncLosingThePushReply,
    SyncLosingTheFirstReply,
    SyncCrashingBeforeBases,
}

/// How often each doing comes up, out of the sum of every weight.
const WEIGHTS: &[(Doing, u32)] = &[
    (Doing::Type, 24),
    (Doing::Return, 6),
    (Doing::Backspace, 7),
    (Doing::MoveCaret, 7),
    (Doing::MoveBlock, 4),
    (Doing::NewNote, 4),
    (Doing::OpenNote, 6),
    (Doing::MoveNoteToRecentlyDeleted, 4),
    (Doing::Restore, 3),
    (Doing::DeleteForGood, 3),
    (Doing::RenameNotebook, 2),
    (Doing::MakeNotebook, 2),
    (Doing::SwitchNotebook, 3),
    (Doing::Save, 8),
    (Doing::Sync, 14),
    (Doing::SyncLosingThePushReply, 3),
    (Doing::SyncLosingTheFirstReply, 2),
    (Doing::SyncCrashingBeforeBases, 2),
];

/// One entry of a generated schedule: what is done, on which device, and a number that chooses among what the
/// device shows when it is done, such as which list row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub device: usize,
    pub doing: Doing,
    pub choice: u32,
}

/// A schedule made from a seed: how many devices, and the entries done on them in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub devices: usize,
    pub entries: Vec<Entry>,
}

/// The fewest and the most devices a schedule runs on.
pub const DEVICES: (u32, u32) = (2, 4);

impl Schedule {
    /// The schedule of `seed`, of `length` entries.
    pub fn of_seed(seed: u64, length: usize) -> Self {
        let mut numbers = SeededNumbers::new(seed);
        let devices = numbers.number_from(DEVICES.0, DEVICES.1);
        let total: u32 = WEIGHTS.iter().map(|(_, weight)| weight).sum();
        let entries = (0..length)
            .map(|_| {
                let device = numbers.number_from(0, devices - 1);
                let mut pick = numbers.number_from(1, total);
                let doing = WEIGHTS
                    .iter()
                    .find(|(_, weight)| {
                        if pick <= *weight {
                            return true;
                        }
                        pick -= weight;
                        false
                    })
                    .map_or(Doing::Type, |(doing, _)| *doing);
                Entry {
                    device: usize::try_from(device).unwrap_or_default(),
                    doing,
                    choice: numbers.number_from(0, u32::MAX - 1),
                }
            })
            .collect();
        Self {
            devices: usize::try_from(devices).unwrap_or(2),
            entries,
        }
    }
}

/// The shortest list of `items` that still `fails`, found by taking out ever smaller runs of items while the rest
/// still fails, so that every item left is needed: taking out any one of them makes the rest pass.
pub fn shortest_failing<T: Clone>(items: &[T], mut fails: impl FnMut(&[T]) -> bool) -> Vec<T> {
    let mut kept = items.to_vec();
    let mut run = kept.len().div_ceil(2).max(1);
    loop {
        let mut start = 0;
        let mut took_out_any = false;
        while start < kept.len() {
            let end = (start + run).min(kept.len());
            let without: Vec<T> = kept[..start].iter().chain(&kept[end..]).cloned().collect();
            if fails(&without) {
                kept = without;
                took_out_any = true;
            } else {
                start = end;
            }
        }
        if run == 1 && !took_out_any {
            return kept;
        }
        if !took_out_any {
            run = run.div_ceil(2);
        }
    }
}
