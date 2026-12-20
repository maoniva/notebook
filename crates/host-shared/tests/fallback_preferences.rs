use host_contract::Appearance;
use host_shared::fallback_preferences;

#[test]
fn the_fallback_preferences_give_utc() {
    let time_zone = fallback_preferences(Appearance::Dark).time_zone;

    assert_eq!(time_zone.first_offset_seconds, 0);
    assert!(time_zone.changes.is_empty());
}
