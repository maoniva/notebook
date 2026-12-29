use crate::id::{BlockId, Id, NoteId, NotebookId, Time};

/// The ids of what is made next, each from the time it is made at and a random part that follows from the seed passed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewIds {
    state: u64,
    numbered_in_order: bool,
}

impl NewIds {
    /// New ids whose random parts all follow from `random_seed`.
    #[must_use]
    pub const fn new(random_seed: u64) -> Self {
        Self {
            state: random_seed,
            numbered_in_order: false,
        }
    }

    /// New ids whose random part counts the ids made, so that ids made at one time sort in the order made.
    #[must_use]
    pub const fn numbered_in_order() -> Self {
        Self {
            state: 0,
            numbered_in_order: true,
        }
    }

    /// The id of a block made at `time`.
    pub fn block_id(&mut self, time: Time) -> BlockId {
        BlockId::new(self.id(time))
    }

    /// The id of a note made at `time`.
    pub fn note_id(&mut self, time: Time) -> NoteId {
        NoteId::new(self.id(time))
    }

    /// The id of a notebook made at `time`.
    pub fn notebook_id(&mut self, time: Time) -> NotebookId {
        NotebookId::new(self.id(time))
    }

    fn id(&mut self, time: Time) -> Id {
        if self.numbered_in_order {
            self.state += 1;
            let mut random = [0; 10];
            random[2..].copy_from_slice(&self.state.to_be_bytes());
            return Id::new(time, random);
        }
        let first = self.next_number().to_le_bytes();
        let second = self.next_number().to_le_bytes();
        let mut random = [0; 10];
        random[..8].copy_from_slice(&first);
        random[8..].copy_from_slice(&second[..2]);
        Id::new(time, random)
    }

    const fn next_number(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
}
