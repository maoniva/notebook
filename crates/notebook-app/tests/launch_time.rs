use std::ffi::OsStr;

use notebook_app::launch_time_given;
use notebook_model::Time;

#[test]
fn a_launch_time_given_in_milliseconds_is_the_time_the_program_launches_at() {
    assert_eq!(
        launch_time_given(Some(OsStr::new("1795348800000"))),
        Time::from_unix_millis(1_795_348_800_000)
    );
}

#[test]
fn without_a_launch_time_that_reads_as_a_number_the_program_launches_at_the_wall_clocks_time() {
    let before = notebook_app::wall_clock();
    for given in [None, Some(OsStr::new("noon"))] {
        assert!(launch_time_given(given) >= before);
    }
}
