use std::time::{Duration, UNIX_EPOCH};

use notebook_sync_net::SystemSources;
use sync_protocol::Timestamp;

#[test]
fn a_system_time_is_the_timestamp_of_its_whole_milliseconds_since_the_epoch() {
    assert_eq!(
        SystemSources::timestamp_of(UNIX_EPOCH + Duration::from_micros(1_763_500_000_000_999)),
        Timestamp::new(1_763_500_000_000).expect("a timestamp")
    );
}

#[test]
fn a_system_clock_set_before_the_epoch_gives_the_epoch() {
    assert_eq!(
        SystemSources::timestamp_of(UNIX_EPOCH - Duration::from_secs(1)),
        Timestamp::new(0).expect("a timestamp")
    );
}

#[test]
fn a_system_clock_set_past_the_largest_timestamp_gives_the_largest_rather_than_the_epoch() {
    assert_eq!(
        SystemSources::timestamp_of(UNIX_EPOCH + Duration::from_millis(9_007_199_254_740_992)),
        Timestamp::new(9_007_199_254_740_991).expect("a timestamp")
    );
}
