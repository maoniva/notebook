use std::time::Duration;

use host_ios_scenarios::clock_moved_on;

#[test]
fn a_scenario_moves_the_clock_on_by_the_seconds_in_its_file() {
    let file = std::env::temp_dir().join(format!("clock-moved-on-{}.txt", std::process::id()));
    let _gone = std::fs::remove_file(&file);
    assert_eq!(clock_moved_on(&file), Duration::ZERO);

    std::fs::write(&file, "301\n").expect("the file is written");
    assert_eq!(clock_moved_on(&file), Duration::from_secs(301));

    std::fs::remove_file(&file).expect("the file is removed");
}
