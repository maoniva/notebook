use notebook_store::{ContentId, PartTransaction, RemoteChangeReceipt, StoreError};

/// The receipt of a remote change made with no sync engine, which stores nothing.
#[derive(Clone, Copy, Debug)]
pub struct NoReceipt;

impl RemoteChangeReceipt for NoReceipt {
    fn run(
        &mut self,
        _transaction: &mut PartTransaction<'_>,
        _written: &[ContentId],
    ) -> Result<(), StoreError> {
        Ok(())
    }
}
