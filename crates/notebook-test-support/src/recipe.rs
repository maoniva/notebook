use std::path::PathBuf;

/// A note of a recipe that is longer than the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LongNote {
    /// Where the note is among the notebook's notes, counting from 0.
    pub note_index: u32,
    /// How many blocks it holds.
    pub block_count: u32,
}

/// The fixed instructions for one generated library. The same recipe always gives the same library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// The recipe's name, which the `generate-library` program takes.
    pub name: &'static str,
    /// The seed every made-up value comes from.
    pub seed: u64,
    /// The name of the library's one notebook.
    pub notebook_name: &'static str,
    /// How many notes the notebook holds.
    pub note_count: u32,
    /// The fewest blocks in a note that is not a long note.
    pub fewest_blocks: u32,
    /// The most blocks in a note that is not a long note.
    pub most_blocks: u32,
    /// The notes that are longer than the rest.
    pub long_notes: &'static [LongNote],
}

impl Recipe {
    /// A small library for tests: a few short notes that hold every kind, indents and formats, all of them in its
    /// newest note.
    pub const SMALL: Self = Self {
        name: "small",
        seed: 14_498,
        notebook_name: "Small generated notebook",
        note_count: 4,
        fewest_blocks: 6,
        most_blocks: 12,
        long_notes: &[],
    };

    /// A large library for speed checks: 240 notes, most of them short, three long and one of 8,200 blocks. Its
    /// newest note ends with headings, list items of each kind and every format, so its first screen shows them.
    pub const LARGE: Self = Self {
        name: "large",
        seed: 469,
        notebook_name: "Large generated notebook",
        note_count: 240,
        fewest_blocks: 1,
        most_blocks: 60,
        long_notes: &[
            LongNote {
                note_index: 30,
                block_count: 1_500,
            },
            LongNote {
                note_index: 120,
                block_count: 8_200,
            },
            LongNote {
                note_index: 200,
                block_count: 3_000,
            },
        ],
    };

    /// Every recipe.
    pub const ALL: [Self; 2] = [Self::SMALL, Self::LARGE];

    /// The recipe called `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|recipe| recipe.name == name)
    }

    /// Where the `generate-library` program writes this recipe's library unless told otherwise: in a folder for the
    /// library file version, so a library made before the version was raised is never opened in its place.
    #[must_use]
    pub fn default_path(&self) -> PathBuf {
        PathBuf::from("/var/tmp/notebook-rust/generated-libraries")
            .join(format!("version-{}", notebook_store::LIBRARY_FILE_VERSION))
            .join(format!("{}.sqlite", self.name))
    }

    pub(crate) fn long_note_block_count(&self, note_index: u32) -> Option<u32> {
        self.long_notes
            .iter()
            .find(|long_note| long_note.note_index == note_index)
            .map(|long_note| long_note.block_count)
    }
}
