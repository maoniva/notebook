use notebook_merge::merge_synced_settings;
use notebook_model::{SettingValue, SyncedEntry, SyncedSettings, Time};
use proptest::prelude::*;

use crate::generated::check;

fn entry(setting: &str, platform: &str, value: Option<i64>, changed: i64) -> SyncedEntry {
    SyncedEntry {
        setting: setting.to_owned(),
        platform: platform.to_owned(),
        value: value.map(SettingValue::Number),
        changed: Time::from_unix_millis(changed),
    }
}

fn settings(entries: &[SyncedEntry]) -> SyncedSettings {
    SyncedSettings::from_entries(entries.to_vec())
}

#[test]
fn the_later_change_of_each_setting_wins_whichever_side_made_it() {
    let local = settings(&[
        entry("line_height", "", Some(16_000), 5),
        entry("text_width", "", Some(700), 1),
    ]);
    let remote = settings(&[
        entry("line_height", "", Some(20_000), 4),
        entry("text_width", "", Some(600), 2),
    ]);

    assert_eq!(
        merge_synced_settings(&local, &remote).entries(),
        [
            entry("line_height", "", Some(16_000), 5),
            entry("text_width", "", Some(600), 2),
        ]
    );
}

#[test]
fn two_values_changed_at_the_same_time_merge_to_the_servers() {
    let local = settings(&[entry("line_height", "", Some(16_000), 5)]);
    let remote = settings(&[entry("line_height", "", Some(20_000), 5)]);

    assert_eq!(merge_synced_settings(&local, &remote), remote);
}

#[test]
fn a_value_cleared_later_stays_cleared_and_one_set_later_is_set_again() {
    let cleared = settings(&[entry("line_height", "", None, 5)]);
    let set_before = settings(&[entry("line_height", "", Some(20_000), 4)]);
    let set_after = settings(&[entry("line_height", "", Some(20_000), 6)]);

    assert_eq!(merge_synced_settings(&set_before, &cleared), cleared);
    assert_eq!(merge_synced_settings(&cleared, &set_after), set_after);
}

#[test]
fn a_setting_no_build_here_knows_and_another_platforms_value_are_kept_beside_the_others() {
    let local = settings(&[entry("font_weight", "ios", Some(300), 1)]);
    let remote = settings(&[
        entry("a_later_setting", "", Some(7), 1),
        entry("font_weight", "macos", Some(350), 2),
    ]);

    assert_eq!(
        merge_synced_settings(&local, &remote).entries(),
        [
            entry("a_later_setting", "", Some(7), 1),
            entry("font_weight", "ios", Some(300), 1),
            entry("font_weight", "macos", Some(350), 2),
        ]
    );
}

fn some_settings() -> impl Strategy<Value = SyncedSettings> {
    let some_entry = (
        proptest::sample::select(vec!["a_later_setting", "font_weight", "line_height"]),
        proptest::sample::select(vec!["", "ios", "macos"]),
        proptest::option::of(0_i64..4),
        0_i64..4,
    )
        .prop_map(|(setting, platform, value, changed)| entry(setting, platform, value, changed));
    proptest::collection::vec(some_entry, 0..8).prop_map(SyncedSettings::from_entries)
}

#[test]
fn merged_settings_lose_no_entry_and_settle_and_order_matters_only_for_equal_times() {
    check(&(some_settings(), some_settings()), |(local, remote)| {
        let merged = merge_synced_settings(&local, &remote);
        prop_assert_eq!(&merge_synced_settings(&local, &local), &local);
        prop_assert_eq!(&merge_synced_settings(&merged, &remote), &merged);
        prop_assert_eq!(&merge_synced_settings(&remote, &merged), &merged);
        prop_assert_eq!(&merge_synced_settings(&local, &merged), &merged);
        let other_way = merge_synced_settings(&remote, &local);
        prop_assert_eq!(merged.entries().len(), other_way.entries().len());
        for held in local.entries().iter().chain(remote.entries()) {
            let kept = merged.entry(&held.setting, &held.platform);
            prop_assert!(kept.is_some_and(|kept| kept.changed >= held.changed));
            let same_times = local
                .entry(&held.setting, &held.platform)
                .zip(remote.entry(&held.setting, &held.platform))
                .is_some_and(|(local, remote)| local.changed == remote.changed);
            if !same_times {
                prop_assert_eq!(kept, other_way.entry(&held.setting, &held.platform));
            }
        }
        Ok(())
    });
}
