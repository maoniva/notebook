use host_test::TestKeyStore;

/// How a host a script runs against answers the app's key store requests: from a test key store, as the test host
/// does, or by itself, from the platform's own.
pub trait AnswersKeyStore {
    /// Answers the app's key store requests from `key_store` from now on, and after each launch again.
    ///
    /// # Errors
    ///
    /// Returns why the host cannot, as for a host that answers from the platform's own key store.
    fn use_key_store(&mut self, key_store: TestKeyStore) -> Result<(), String> {
        let _ = key_store;
        Err("only the test host answers from a test key store".to_owned())
    }

    /// The test key store the host answers from, if it was given one.
    fn key_store(&mut self) -> Option<&mut TestKeyStore> {
        None
    }

    /// Answers every key store request the app made that has no reply yet.
    fn answer_key_store_requests(&mut self) {}
}
