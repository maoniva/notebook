use crate::random::SeededNumbers;

/// What a person, the platform, the network or another device does in one entry of a generated undo run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    TypeWord,
    TypeWordsForTenSeconds,
    TypeLetter,
    Pause,
    Backspace,
    DeleteWord,
    Return,
    MoveCaret,
    SelectMore,
    ChangeBlocks,
    DeleteAcrossBlocks,
    Scroll,
    Click,
    Tap,
    NewNote,
    DeleteNote,
    CorrectWord,
    ChangeNothingBeforeRedo,
    DeleteLettersTypedWithPauses,
    DeleteAllBeforeANewBlock,
    Compose,
    OpenNote,
    Undo,
    Redo,
    GetOwnPushBack,
    OtherDeviceChanges,
    OtherDeviceDeletesAllBeforeANewBlock,
}

const ON_THE_OTHER_DEVICE: [Doing; 2] = [
    Doing::OtherDeviceChanges,
    Doing::OtherDeviceDeletesAllBeforeANewBlock,
];

const WEIGHTS: &[(Doing, u32)] = &[
    (Doing::TypeWord, 22),
    (Doing::TypeWordsForTenSeconds, 1),
    (Doing::TypeLetter, 8),
    (Doing::Pause, 8),
    (Doing::Backspace, 12),
    (Doing::DeleteWord, 3),
    (Doing::Return, 5),
    (Doing::MoveCaret, 6),
    (Doing::SelectMore, 4),
    (Doing::ChangeBlocks, 8),
    (Doing::DeleteAcrossBlocks, 5),
    (Doing::Scroll, 4),
    (Doing::Click, 5),
    (Doing::Tap, 3),
    (Doing::NewNote, 6),
    (Doing::DeleteNote, 5),
    (Doing::CorrectWord, 4),
    (Doing::ChangeNothingBeforeRedo, 5),
    (Doing::DeleteLettersTypedWithPauses, 4),
    (Doing::DeleteAllBeforeANewBlock, 3),
    (Doing::Compose, 5),
    (Doing::OpenNote, 4),
    (Doing::Undo, 12),
    (Doing::Redo, 7),
    (Doing::GetOwnPushBack, 2),
    (Doing::OtherDeviceChanges, 5),
    (Doing::OtherDeviceDeletesAllBeforeANewBlock, 3),
];

/// One entry of a generated undo run: what is done, and a number that chooses among what the app shows when it is
/// done, such as which note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub doing: Doing,
    pub choice: u32,
}

/// How many notes of nine blocks the library holds at the start, and how tall the app area is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub notes: usize,
    pub app_area_height: usize,
}

impl Place {
    /// A library that stays loaded whole, so that what the notebook holds is seen after every step.
    pub const WHOLLY_LOADED: Self = Self {
        notes: 3,
        app_area_height: 2400,
    };

    const PARTLY_LOADED: Self = Self {
        notes: 6,
        app_area_height: 360,
    };
}

/// A generated undo run made from a seed: where it runs, and the entries done in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub place: Place,
    pub entries: Vec<Entry>,
}

impl Schedule {
    /// The run of `seed`, of `length` entries. One seed in three has a library that is not loaded whole, and in one of two
    /// another device changes the library too.
    pub fn of_seed(seed: u64, length: usize) -> Self {
        let mut numbers = SeededNumbers::new(seed);
        let place = if numbers.chance(1, 3) {
            Place::PARTLY_LOADED
        } else {
            Place::WHOLLY_LOADED
        };
        let left_alone = numbers.chance(1, 2);
        let weights: Vec<(Doing, u32)> = WEIGHTS
            .iter()
            .copied()
            .filter(|(doing, _)| !(left_alone && ON_THE_OTHER_DEVICE.contains(doing)))
            .collect();
        let total: u32 = weights.iter().map(|(_, weight)| weight).sum();
        let entries = (0..length)
            .map(|_| Entry {
                doing: picked(&weights, numbers.number_from(1, total)),
                choice: numbers.number_from(0, u32::MAX - 1),
            })
            .collect();
        Self { place, entries }
    }
}

fn picked(weights: &[(Doing, u32)], mut pick: u32) -> Doing {
    for (doing, weight) in weights {
        if pick <= *weight {
            return *doing;
        }
        pick -= weight;
    }
    Doing::TypeWord
}
