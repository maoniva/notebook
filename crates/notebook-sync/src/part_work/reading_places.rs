use notebook_model::{NoteId, OrderKey};
use notebook_store::{ContentId, PartTransaction, StoreError};

use super::PlaceRead;

pub fn read_place(
    transaction: &mut PartTransaction<'_>,
    note: NoteId,
    order_key: OrderKey,
) -> Result<PlaceRead, StoreError> {
    let holder = match transaction.read_block_at_order_key(note, &order_key)? {
        Some(block) => {
            let change_number = transaction
                .read_content(ContentId::Block(block.id()))?
                .change_number;
            Some((block, change_number))
        }
        None => None,
    };
    Ok(PlaceRead {
        next: transaction.read_order_key_after(note, &order_key)?,
        note,
        order_key,
        holder,
    })
}
