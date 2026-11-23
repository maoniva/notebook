/// Numbers that look random and come from a seed, so a recipe gives the same library every time.
///
/// This is `SplitMix64`, which is short and good enough for test data.
#[derive(Debug)]
pub struct SeededNumbers(u64);

impl SeededNumbers {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub const fn next_number(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from `low` to `high`, both included.
    pub fn number_from(&mut self, low: u32, high: u32) -> u32 {
        let width = u64::from(high - low) + 1;
        low + u32::try_from(self.next_number() % width).expect("the number is below the width")
    }

    /// Whether a chance of `chance` in `out_of` came up.
    pub fn chance(&mut self, chance: u32, out_of: u32) -> bool {
        self.number_from(1, out_of) <= chance
    }

    pub fn bytes<const COUNT: usize>(&mut self) -> [u8; COUNT] {
        let mut bytes = [0; COUNT];
        for chunk in bytes.chunks_mut(8) {
            let number = self.next_number().to_le_bytes();
            chunk.copy_from_slice(&number[..chunk.len()]);
        }
        bytes
    }
}
