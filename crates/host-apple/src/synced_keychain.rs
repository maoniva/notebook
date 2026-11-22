use std::ptr::{self, NonNull};

use host_contract::{Secret, SecretBytes, SecretStore, ServiceFailure};
use host_shared::{PlatformKeyStore, SecretWrite};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFData, CFDictionary, CFRetained, CFString, CFType,
};
use objc2_security::{
    SecItemAdd, SecItemCopyMatching, SecItemDelete, errSecDuplicateItem, errSecItemNotFound,
    errSecMissingEntitlement, errSecSuccess, kSecAttrAccessible,
    kSecAttrAccessibleAfterFirstUnlock, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
    kSecAttrAccount, kSecAttrService, kSecAttrSynchronizable, kSecClass, kSecClassGenericPassword,
    kSecMatchLimit, kSecMatchLimitAll, kSecMatchLimitOne, kSecReturnAttributes, kSecReturnData,
    kSecUseDataProtectionKeychain, kSecValueData,
};

const SUCCESS: i32 = errSecSuccess;
const DUPLICATE_ITEM: i32 = errSecDuplicateItem;
const ITEM_NOT_FOUND: i32 = errSecItemNotFound;
const MISSING_ENTITLEMENT: i32 = errSecMissingEntitlement;

/// The key store of the Apple hosts: generic passwords in the data protection keychain.
///
/// iCloud Keychain carries an item to the person's other devices when its store is shared
/// (`docs/research/apple-synced-keychain.md`).
///
/// Every call names the class, the service, `kSecAttrSynchronizable` (true for a shared store) and the data
/// protection keychain, and no access group, so the item is in the app identifier's group. A shared item is readable
/// after the device's first unlock and syncs; one that is not stays on this device. A write never updates an item:
/// one already there is read back and kept. A delete of a shared item removes it from every device. An app not signed
/// for the keychain is answered unavailable.
#[derive(Debug, Default)]
pub struct SyncedKeychain;

impl PlatformKeyStore for SyncedKeychain {
    fn read_all(&mut self, store: &SecretStore) -> Result<Vec<Secret>, ServiceFailure> {
        let mut secrets = Vec::new();
        for account in accounts(store)? {
            if let Some(bytes) = read_one(store, &account)? {
                secrets.push(Secret {
                    account,
                    bytes: SecretBytes(bytes),
                });
            }
        }
        secrets.sort_by(|first, second| first.account.cmp(&second.account));
        Ok(secrets)
    }

    fn write_new(
        &mut self,
        store: &SecretStore,
        account: &str,
        bytes: &SecretBytes,
    ) -> Result<SecretWrite, ServiceFailure> {
        let names = SecurityNames::get();
        let value = CFData::from_bytes(&bytes.0);
        let accessible = if store.shared {
            names.after_first_unlock
        } else {
            names.after_first_unlock_this_device_only
        };
        let attributes = query(
            store,
            Some(account),
            &[
                (names.accessible, accessible.as_ref()),
                (names.value_data, value.as_ref()),
            ],
        );
        // SAFETY: the attributes are a dictionary of strings to Core Foundation values, as `SecItemAdd` takes, and no
        // result is asked for, so a null pointer is allowed.
        let status = unsafe { SecItemAdd(attributes.as_opaque(), ptr::null_mut()) };
        match status {
            SUCCESS => Ok(SecretWrite::Written),
            DUPLICATE_ITEM => read_one(store, account)?
                .map(|held| SecretWrite::AlreadyThere(SecretBytes(held)))
                .ok_or(ServiceFailure::Refused),
            _ => Err(failure(status)),
        }
    }

    fn delete(&mut self, store: &SecretStore, account: &str) -> Result<(), ServiceFailure> {
        let query = query(store, Some(account), &[]);
        // SAFETY: the query is a dictionary of strings to Core Foundation values, as `SecItemDelete` takes.
        let status = unsafe { SecItemDelete(query.as_opaque()) };
        match status {
            SUCCESS | ITEM_NOT_FOUND => Ok(()),
            _ => Err(failure(status)),
        }
    }
}

/// The Security framework's names for the keys and values of a keychain query.
struct SecurityNames {
    class: &'static CFString,
    generic_password: &'static CFString,
    service: &'static CFString,
    account: &'static CFString,
    synchronizable: &'static CFString,
    data_protection_keychain: &'static CFString,
    accessible: &'static CFString,
    after_first_unlock: &'static CFString,
    after_first_unlock_this_device_only: &'static CFString,
    value_data: &'static CFString,
    return_data: &'static CFString,
    return_attributes: &'static CFString,
    match_limit: &'static CFString,
    match_limit_one: &'static CFString,
    match_limit_all: &'static CFString,
}

impl SecurityNames {
    fn get() -> Self {
        // SAFETY: each is a constant string the Security framework defines before any code runs and never frees.
        unsafe {
            Self {
                class: kSecClass,
                generic_password: kSecClassGenericPassword,
                service: kSecAttrService,
                account: kSecAttrAccount,
                synchronizable: kSecAttrSynchronizable,
                data_protection_keychain: kSecUseDataProtectionKeychain,
                accessible: kSecAttrAccessible,
                after_first_unlock: kSecAttrAccessibleAfterFirstUnlock,
                after_first_unlock_this_device_only:
                    kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
                value_data: kSecValueData,
                return_data: kSecReturnData,
                return_attributes: kSecReturnAttributes,
                match_limit: kSecMatchLimit,
                match_limit_one: kSecMatchLimitOne,
                match_limit_all: kSecMatchLimitAll,
            }
        }
    }
}

fn accounts(store: &SecretStore) -> Result<Vec<String>, ServiceFailure> {
    let names = SecurityNames::get();
    let query = query(
        store,
        None,
        &[
            (names.return_attributes, CFBoolean::new(true).as_ref()),
            (names.match_limit, names.match_limit_all.as_ref()),
        ],
    );
    let Some(found) = copy_matching(&query)? else {
        return Ok(Vec::new());
    };
    let found = found
        .downcast::<CFArray>()
        .map_err(|_not_an_array| ServiceFailure::Refused)?;
    // SAFETY: every element of a Core Foundation array is a Core Foundation value.
    let items = unsafe { found.cast_unchecked::<CFType>() };
    let mut accounts = Vec::new();
    for index in 0..items.len() {
        let Some(attributes) = items
            .get(index)
            .and_then(|item| item.downcast::<CFDictionary>().ok())
        else {
            continue;
        };
        // SAFETY: the dictionary returned for `kSecReturnAttributes` has strings as keys and Core Foundation values.
        let attributes = unsafe { attributes.cast_unchecked::<CFString, CFType>() };
        let account = attributes
            .get(names.account)
            .and_then(|account| account.downcast::<CFString>().ok());
        if let Some(account) = account {
            accounts.push(account.to_string());
        }
    }
    Ok(accounts)
}

fn read_one(store: &SecretStore, account: &str) -> Result<Option<Vec<u8>>, ServiceFailure> {
    let names = SecurityNames::get();
    let query = query(
        store,
        Some(account),
        &[
            (names.return_data, CFBoolean::new(true).as_ref()),
            (names.match_limit, names.match_limit_one.as_ref()),
        ],
    );
    let Some(found) = copy_matching(&query)? else {
        return Ok(None);
    };
    let data = found
        .downcast::<CFData>()
        .map_err(|_not_data| ServiceFailure::Refused)?;
    Ok(Some(data.to_vec()))
}

fn copy_matching(
    query: &CFDictionary<CFString, CFType>,
) -> Result<Option<CFRetained<CFType>>, ServiceFailure> {
    let mut result: *const CFType = ptr::null();
    // SAFETY: the query is a dictionary of strings to Core Foundation values, as `SecItemCopyMatching` takes, and
    // `result` is a valid place for the pointer it writes.
    let status = unsafe { SecItemCopyMatching(query.as_opaque(), &raw mut result) };
    match status {
        SUCCESS => Ok(NonNull::new(result.cast_mut()).map(|found| {
            // SAFETY: `SecItemCopyMatching` follows the copy rule, so the caller owns the one reference it returned.
            unsafe { CFRetained::from_raw(found) }
        })),
        ITEM_NOT_FOUND => Ok(None),
        _ => Err(failure(status)),
    }
}

fn query(
    store: &SecretStore,
    account: Option<&str>,
    more: &[(&CFString, &CFType)],
) -> CFRetained<CFDictionary<CFString, CFType>> {
    let names = SecurityNames::get();
    let service = CFString::from_str(&store.service);
    let account = account.map(CFString::from_str);
    let synchronizable = CFBoolean::new(store.shared);
    let data_protection = CFBoolean::new(true);
    let mut pairs: Vec<(&CFString, &CFType)> = vec![
        (names.class, names.generic_password.as_ref()),
        (names.service, service.as_ref()),
        (names.synchronizable, synchronizable.as_ref()),
        (names.data_protection_keychain, data_protection.as_ref()),
    ];
    if let Some(account) = &account {
        pairs.push((names.account, account.as_ref()));
    }
    pairs.extend_from_slice(more);
    let (keys, values): (Vec<&CFString>, Vec<&CFType>) = pairs.into_iter().unzip();
    CFDictionary::from_slices(&keys, &values)
}

const fn failure(status: i32) -> ServiceFailure {
    if status == MISSING_ENTITLEMENT {
        ServiceFailure::Unavailable
    } else {
        ServiceFailure::Refused
    }
}
