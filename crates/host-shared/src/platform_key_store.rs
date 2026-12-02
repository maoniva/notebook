use std::fmt;

use host_contract::{Secret, SecretBytes, SecretStore, ServiceFailure};

/// A key store a host answers the app's secret requests from, as the contract's host services say.
pub trait PlatformKeyStore: fmt::Debug {
    /// Every secret of `store`.
    ///
    /// # Errors
    ///
    /// Returns why the store could not be read.
    fn read_all(&mut self, store: &SecretStore) -> Result<Vec<Secret>, ServiceFailure>;

    /// Keeps `bytes` as the secret `account` of `store`, or gives the bytes it already holds for that account and
    /// keeps them.
    ///
    /// # Errors
    ///
    /// Returns why the store kept nothing.
    fn write_new(
        &mut self,
        store: &SecretStore,
        account: &str,
        bytes: &SecretBytes,
    ) -> Result<SecretWrite, ServiceFailure>;

    /// Removes the secret `account` of `store`, which is done when the store did not hold it.
    ///
    /// # Errors
    ///
    /// Returns why the store could not remove it.
    fn delete(&mut self, store: &SecretStore, account: &str) -> Result<(), ServiceFailure>;
}

/// What a write to a key store did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretWrite {
    /// The store keeps the bytes written.
    Written,
    /// The store held the account already, with these bytes, and kept them.
    AlreadyThere(SecretBytes),
}
