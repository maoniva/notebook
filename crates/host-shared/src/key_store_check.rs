use host_contract::{Secret, SecretBytes, SecretStore, ServiceFailure, ServiceResult};

use crate::{PlatformKeyStore, SecretWrite};

/// The key store of a host that keeps no secrets: every request is answered unavailable.
#[derive(Debug, Default)]
pub struct UnavailableKeyStore;

impl PlatformKeyStore for UnavailableKeyStore {
    fn read_all(&mut self, _store: &SecretStore) -> Result<Vec<Secret>, ServiceFailure> {
        Err(ServiceFailure::Unavailable)
    }

    fn write_new(
        &mut self,
        _store: &SecretStore,
        _account: &str,
        _bytes: &SecretBytes,
    ) -> Result<SecretWrite, ServiceFailure> {
        Err(ServiceFailure::Unavailable)
    }

    fn delete(&mut self, _store: &SecretStore, _account: &str) -> Result<(), ServiceFailure> {
        Err(ServiceFailure::Unavailable)
    }
}

/// The account of the throwaway key the check writes.
pub const KEY_STORE_CHECK_ACCOUNT: &str = "key-store-check";

const THROWAWAY_KEY: [u8; 17] = [
    1, 0x6b, 0x65, 0x79, 0x2d, 0x73, 0x74, 0x6f, 0x72, 0x65, 0x2d, 0x63, 0x68, 0x65, 0x63, 0x6b,
    0x21,
];
const OTHER_KEY: [u8; 17] = [
    1, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff,
];

/// What [`check_key_store`] asked and was answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyStoreCheck {
    /// Every answer was the one a key store that keeps secrets gives.
    pub passed: bool,
    lines: Vec<String>,
}

impl KeyStoreCheck {
    /// Each call and its answer, in order, with no secret's bytes.
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Writes each line and then whether the check passed to standard error, each after `program`'s name, and gives
    /// the exit code a program that ran it ends with.
    #[must_use]
    pub fn report(&self, program: &str) -> std::process::ExitCode {
        for line in &self.lines {
            eprintln!("{program}: key store check: {line}");
        }
        let verdict = if self.passed { "passed" } else { "failed" };
        eprintln!("{program}: key store check {verdict}");
        if self.passed {
            std::process::ExitCode::SUCCESS
        } else {
            std::process::ExitCode::FAILURE
        }
    }

    fn said(&mut self, line: String, as_expected: bool) {
        self.lines.push(line);
        self.passed &= as_expected;
    }
}

/// Shows on a device that its key store keeps a secret, never overwrites it, and removes it.
///
/// It writes a throwaway key of 17 bytes as the account [`KEY_STORE_CHECK_ACCOUNT`] of `store`, writes it again with
/// other bytes, reads the store, deletes the key and reads the store again, after deleting any key a check left
/// before.
pub fn check_key_store(key_store: &mut dyn PlatformKeyStore, store: &SecretStore) -> KeyStoreCheck {
    let account = KEY_STORE_CHECK_ACCOUNT;
    let throwaway = SecretBytes(THROWAWAY_KEY.to_vec());
    let mut check = KeyStoreCheck {
        passed: true,
        lines: Vec::new(),
    };
    let deleted = key_store.delete(store, account);
    check.said(
        format!("DeleteSecret {account}: {}", deleted_answer(deleted)),
        deleted.is_ok(),
    );
    let written = key_store.write_new(store, account, &throwaway);
    check.said(
        format!("WriteSecret {account}: {}", write_answer(&written)),
        written == Ok(SecretWrite::Written),
    );
    let again = key_store.write_new(store, account, &SecretBytes(OTHER_KEY.to_vec()));
    check.said(
        format!("WriteSecret {account} again: {}", write_answer(&again)),
        again == Ok(SecretWrite::AlreadyThere(throwaway.clone())),
    );
    let read = read_answer(key_store, store, &throwaway);
    check.said(read.0, read.1);
    let deleted = key_store.delete(store, account);
    check.said(
        format!("DeleteSecret {account}: {}", deleted_answer(deleted)),
        deleted.is_ok(),
    );
    let gone = key_store.read_all(store);
    let none_left = gone
        .as_ref()
        .is_ok_and(|secrets| secrets.iter().all(|secret| secret.account != account));
    let line = match &gone {
        Ok(_) if none_left => format!("ReadSecrets: no {account}"),
        Ok(_) => format!("ReadSecrets: {account} is still there"),
        Err(failure) => format!("ReadSecrets: {:?}", ServiceResult::Failed(*failure)),
    };
    check.said(line, none_left);
    check
}

fn deleted_answer(deleted: Result<(), host_contract::ServiceFailure>) -> String {
    format!(
        "{:?}",
        deleted.map_or_else(ServiceResult::Failed, |()| ServiceResult::SecretDeleted)
    )
}

fn write_answer(written: &Result<SecretWrite, host_contract::ServiceFailure>) -> String {
    let result = match written {
        Ok(SecretWrite::Written) => ServiceResult::SecretWritten,
        Ok(SecretWrite::AlreadyThere(held)) => ServiceResult::SecretAlreadyThere(held.clone()),
        Err(failure) => ServiceResult::Failed(*failure),
    };
    format!("{result:?}")
}

fn read_answer(
    key_store: &mut dyn PlatformKeyStore,
    store: &SecretStore,
    throwaway: &SecretBytes,
) -> (String, bool) {
    let account = KEY_STORE_CHECK_ACCOUNT;
    match key_store.read_all(store) {
        Ok(secrets) => match secrets.iter().find(|secret| secret.account == account) {
            Some(secret) if secret.bytes == *throwaway => (
                format!(
                    "ReadSecrets: {account} of {} bytes, the bytes written",
                    secret.bytes.0.len()
                ),
                true,
            ),
            Some(secret) => (
                format!(
                    "ReadSecrets: {account} of {} bytes, not the bytes written",
                    secret.bytes.0.len()
                ),
                false,
            ),
            None => (format!("ReadSecrets: no {account}"), false),
        },
        Err(failure) => (
            format!("ReadSecrets: {:?}", ServiceResult::Failed(failure)),
            false,
        ),
    }
}
