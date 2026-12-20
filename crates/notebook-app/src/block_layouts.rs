#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayingOut {
    EveryLoadedBlock,
    OnlyBlocksLaidOut,
}
