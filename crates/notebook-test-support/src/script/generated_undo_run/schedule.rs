use crate::random::SeededNumbers;

/// What a person, the platform, the network or another device does in one entry of a generated undo run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    InText(DoingInText),
    Pause,
    Scroll,
    Click,
    Tap,
    NewNote,
    DeleteNote,
    OpenNote,
    Undo,
    Redo,
    GetOwnPushBack,
    OtherDeviceChanges,
    OtherDeviceDeletesAllBeforeANewBlock,
}

/// What is done in the text, which has the keyboard focus first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoingInText {
    TypeWord,
    TypeWordsForTenSeconds,
    TypeLetter,
    Backspace,
    DeleteWord,
    Return,
    MoveCaret,
    SelectMore,
    ChangeBlocks,
    DeleteAcrossBlocks,
    CorrectWord,
    ChangeNothingBeforeRedo,
    DeleteLettersTypedWithPauses,
    DeleteAllBeforeANewBlock,
    Compose,
}

const ON_THE_OTHER_DEVICE: [Doing; 2] = [
    Doing::OtherDeviceChanges,
    Doing::OtherDeviceDeletesAllBeforeANewBlock,
];

const WEIGHTS: &[(Doing, u32)] = &[
    (Doing::InText(DoingInText::TypeWord), 22),
    (Doing::InText(DoingInText::TypeWordsForTenSeconds), 1),
    (Doing::InText(DoingInText::TypeLetter), 8),
    (Doing::Pause, 8),
    (Doing::InText(DoingInText::Backspace), 12),
    (Doing::InText(DoingInText::DeleteWord), 3),
    (Doing::InText(DoingInText::Return), 5),
    (Doing::InText(DoingInText::MoveCaret), 6),
    (Doing::InText(DoingInText::SelectMore), 4),
    (Doing::InText(DoingInText::ChangeBlocks), 8),
    (Doing::InText(DoingInText::DeleteAcrossBlocks), 5),
    (Doing::Scroll, 4),
    (Doing::Click, 5),
    (Doing::Tap, 3),
    (Doing::NewNote, 6),
    (Doing::DeleteNote, 5),
    (Doing::InText(DoingInText::CorrectWord), 4),
    (Doing::InText(DoingInText::ChangeNothingBeforeRedo), 5),
    (Doing::InText(DoingInText::DeleteLettersTypedWithPauses), 4),
    (Doing::InText(DoingInText::DeleteAllBeforeANewBlock), 3),
    (Doing::InText(DoingInText::Compose), 5),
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
pub struct LibraryShape {
    pub notes: usize,
    pub app_area_height: usize,
}

impl LibraryShape {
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

/// A generated undo run made from a seed: the library it starts with, and the entries done in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub library_shape: LibraryShape,
    pub entries: Vec<Entry>,
}

impl Schedule {
    /// The run of `seed`, of `length` entries. One seed in three has a library that is not loaded whole, and in one of
    /// two another device changes the library too.
    pub fn of_seed(seed: u64, length: usize) -> Self {
        let mut numbers = SeededNumbers::new(seed);
        let library_shape = if numbers.chance(1, 3) {
            LibraryShape::PARTLY_LOADED
        } else {
            LibraryShape::WHOLLY_LOADED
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
        Self {
            library_shape,
            entries,
        }
    }
}

fn picked(weights: &[(Doing, u32)], mut pick: u32) -> Doing {
    for (doing, weight) in weights {
        if pick <= *weight {
            return *doing;
        }
        pick -= weight;
    }
    unreachable!("a pick is at most the sum of the weights")
}
