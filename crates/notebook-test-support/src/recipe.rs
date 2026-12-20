use std::path::PathBuf;

/// A note of a recipe that is longer than the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LongNote {
    /// Where the note is among the notebook's notes, counting from 0.
    pub note_index: u32,
    /// How many blocks it holds.
    pub block_count: u32,
}

/// A notebook of a recipe beside its first, of short notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherNotebook {
    /// Its name.
    pub name: &'static str,
    /// How many notes it holds.
    pub note_count: u32,
}

/// The fixed instructions for one generated library. The same recipe always gives the same library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// The recipe's name, which the `generate-library` program takes.
    pub name: &'static str,
    /// The seed every made-up value comes from.
    pub seed: u64,
    /// The name of the library's first notebook.
    pub notebook_name: &'static str,
    /// How many notes the first notebook holds.
    pub note_count: u32,
    /// The fewest blocks in a note that is not a long note.
    pub fewest_blocks: u32,
    /// The most blocks in a note that is not a long note.
    pub most_blocks: u32,
    /// The notes of the first notebook that are longer than the rest.
    pub long_notes: &'static [LongNote],
    /// The notebooks beside the first, each of short notes.
    pub other_notebooks: &'static [OtherNotebook],
}

impl Recipe {
    /// A small library for tests: a few short notes that hold every kind but the dash, indents and formats, all of
    /// them in its newest note.
    pub const SMALL: Self = Self {
        name: "small",
        seed: 14_498,
        notebook_name: "Small generated notebook",
        note_count: 4,
        fewest_blocks: 6,
        most_blocks: 12,
        long_notes: &[],
        other_notebooks: &[],
    };

    /// A large library for speed checks: 240 notes, most of them short, three long and one of 8,200 blocks. Its
    /// newest note ends with headings, list items of each kind but the dash, and every format, so its first screen
    /// shows them.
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
        other_notebooks: &[],
    };

    /// A library of three notebooks for tests: "Journal" of three short notes, which opens first by name, "Recipes"
    /// of two and "Work" of four.
    pub const NOTEBOOKS: Self = Self {
        name: "notebooks",
        seed: 129,
        notebook_name: "Journal",
        note_count: 3,
        fewest_blocks: 1,
        most_blocks: 4,
        long_notes: &[],
        other_notebooks: &[
            OtherNotebook {
                name: "Work",
                note_count: 4,
            },
            OtherNotebook {
                name: "Recipes",
                note_count: 2,
            },
        ],
    };

    /// Every recipe.
    pub const ALL: [Self; 3] = [Self::SMALL, Self::LARGE, Self::NOTEBOOKS];

    /// The recipe called `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|recipe| recipe.name == name)
    }

    /// Where the `generate-library` program writes this recipe's library unless told otherwise: in a folder for the
    /// library file version and the tables a new file is made with, so a library made before the version was
    /// raised, or by another branch that took the same version for other tables, is never opened in its place.
    #[must_use]
    pub fn default_path(&self) -> PathBuf {
        PathBuf::from("/var/tmp/notebook-rust/generated-libraries")
            .join(format!(
                "version-{}-{:08x}",
                notebook_store::LIBRARY_FILE_VERSION,
                notebook_store::library_file_tables_fingerprint()
            ))
            .join(format!("{}.sqlite", self.name))
    }

    pub(crate) fn long_note_block_count(&self, note_index: u32) -> Option<u32> {
        self.long_notes
            .iter()
            .find(|long_note| long_note.note_index == note_index)
            .map(|long_note| long_note.block_count)
    }
}
