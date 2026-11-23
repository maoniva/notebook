use notebook_model::BlockId;

/// A laid out block and where it sits in the notebook view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlacedBlock {
    /// The block.
    pub block: BlockId,
    /// How far its top is from the top of the notebook view, in whole pixels.
    pub block_top: u64,
    /// Its height as laid out.
    pub height: u32,
}

impl PlacedBlock {
    /// How far its bottom is from the top of the notebook view, in whole pixels.
    #[must_use]
    pub fn bottom(&self) -> u64 {
        self.block_top + u64::from(self.height)
    }

    /// Whether the notebook y `notebook_y` is on the block, from its top to just above its bottom.
    #[must_use]
    pub fn holds(&self, notebook_y: u64) -> bool {
        (self.block_top..self.bottom()).contains(&notebook_y)
    }
}

/// A block, and how far its top sits below the top of the viewport. Negative when the block starts above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewportAnchor {
    /// The block.
    pub block: BlockId,
    /// How far the block's top sits below the top of the viewport, in whole pixels.
    pub distance_below_viewport_top: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchoring {
    KeepWhatIsOnScreen,
    KeepEditedNoteView,
    KeepViewportOffset,
    MoveToAnchor,
}
