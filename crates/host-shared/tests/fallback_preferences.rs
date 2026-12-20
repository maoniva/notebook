use host_contract::{Appearance, TimeZoneOffsets};
use host_shared::fallback_preferences;

#[test]
fn the_fallback_preferences_give_utc() {
    assert_eq!(
        fallback_preferences(Appearance::Dark).time_zone,
        TimeZoneOffsets::utc()
    );
}
