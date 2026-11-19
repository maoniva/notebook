use notebook_model::{BlockId, Id, NoteId, NotebookId, Time};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewIds(u64);

impl NewIds {
    pub const fn new(random_seed: u64) -> Self {
        Self(random_seed)
    }

    pub fn block_id(&mut self, time: Time) -> BlockId {
        BlockId::new(self.id(time))
    }

    pub fn note_id(&mut self, time: Time) -> NoteId {
        NoteId::new(self.id(time))
    }

    pub fn notebook_id(&mut self, time: Time) -> NotebookId {
        NotebookId::new(self.id(time))
    }

    fn id(&mut self, time: Time) -> Id {
        let first = self.next_number().to_le_bytes();
        let second = self.next_number().to_le_bytes();
        let mut random = [0; 10];
        random[..8].copy_from_slice(&first);
        random[8..].copy_from_slice(&second[..2]);
        Id::new(time, random)
    }

    const fn next_number(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }
}
