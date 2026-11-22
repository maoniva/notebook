use objc2_core_foundation::CFString;
use objc2_security::SecTask;

const APP_IDENTIFIER_ENTITLEMENT: &str = "com.apple.application-identifier";

/// Whether this program's signature claims an application identifier, which a profile in the Mac app's bundle allows.
///
/// Without one, as when it is signed ad hoc, the keychain answers every call that would write with
/// `errSecMissingEntitlement` and every read with not found (`docs/research/apple-synced-keychain.md`).
#[must_use]
pub fn signed_for_keychain() -> bool {
    // SAFETY: no allocator is given, so the default one is used, and the task returned is owned by the caller.
    let Some(task) = (unsafe { SecTask::from_self(None) }) else {
        return false;
    };
    let entitlement = CFString::from_str(APP_IDENTIFIER_ENTITLEMENT);
    // SAFETY: a null error pointer is allowed, and the value returned is owned by the caller.
    let claimed = unsafe { task.value_for_entitlement(&entitlement, std::ptr::null_mut()) };
    claimed.is_some_and(|value| value.downcast::<CFString>().is_ok())
}
