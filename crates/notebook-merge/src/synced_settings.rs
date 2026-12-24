use notebook_model::SyncedSettings;

/// Merges `local`, this device's synced entries of one holder, and `remote`, the server's, with no base.
///
/// The result holds every setting's name and platform either holds, and where both hold one, the entry changed later,
/// or the server's when they changed at the same time. A cleared value and a setting this build does not know merge as any
/// other.
#[must_use]
pub fn merge_synced_settings(local: &SyncedSettings, remote: &SyncedSettings) -> SyncedSettings {
    let mut merged = local.clone();
    for entry in remote.entries() {
        let local_is_later = merged
            .entry(&entry.setting, &entry.platform)
            .is_some_and(|held| held.changed > entry.changed);
        if !local_is_later {
            merged.put(entry.clone());
        }
    }
    merged
}
