use notebook_store::{ContentId, PartTransaction, StoreError};

use super::PartWorkAnswer;
use crate::sync_tables::read_unconfirmed;

pub fn read_records_gone(
    transaction: &mut PartTransaction<'_>,
    after: Option<ContentId>,
    count: u32,
) -> Result<PartWorkAnswer, StoreError> {
    let unconfirmed = read_unconfirmed(transaction, after, count)?;
    let last_read = unconfirmed.last().map(|record| record.id);
    let mut gone = Vec::new();
    for record in unconfirmed {
        let waits_for_its_first_push =
            record.never_held && transaction.read_content(record.id)?.change_number.is_some();
        if !waits_for_its_first_push {
            gone.push(record.id);
        }
    }
    Ok(PartWorkAnswer::Unconfirmed { gone, last_read })
}
