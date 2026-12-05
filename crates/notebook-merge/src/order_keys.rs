use notebook_model::{Block, BlockId, OrderKey};

/// The block that leaves an order key two blocks of one note hold, and the key it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedBlock {
    /// The block that moves.
    pub id: BlockId,
    /// Its new order key.
    pub order_key: OrderKey,
}

/// Which of `arriving` and `holder`, two blocks at the order key `order_key`, moves, and where.
///
/// The block with the smaller id keeps the key, and the other takes a key between it and `next`, the next key in the
/// note.
///
/// # Panics
///
/// If `next` is not greater than `order_key`.
#[must_use]
pub fn order_key_clash(
    arriving: BlockId,
    holder: BlockId,
    order_key: &OrderKey,
    next: Option<&OrderKey>,
) -> MovedBlock {
    MovedBlock {
        id: arriving.max(holder),
        order_key: OrderKey::between(Some(order_key), next),
    }
}

impl MovedBlock {
    /// `block`, the block that moves, at its new order key.
    #[must_use]
    pub fn applied_to(&self, block: &Block) -> Block {
        block.clone().with_order_key(self.order_key.clone())
    }
}
