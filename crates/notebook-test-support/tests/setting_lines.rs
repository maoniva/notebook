use crate::support::failure_of;

const ONE_NOTEBOOK: &str = "notebook \"Journal\"
note
  body \"Milk\"
host linux desktop
app area 800 by 600
launched at 2026-01-01 12:00:00
";

#[test]
fn a_setting_unlike_the_one_expected_is_shown_beside_it() {
    let failure_after = |step: &str| {
        let text = format!("{ONE_NOTEBOOK}setting font \"system\"\nrefresh\n{step}\n");
        failure_of("unlike-setting", &text)
    };

    assert_eq!(
        failure_after("expect setting font \"inter\""),
        "9: expected the setting font \"inter\", but found \"system\""
    );
    assert_eq!(
        failure_after("expect library setting font cleared"),
        "9: expected the library's setting font cleared, but found \"system\""
    );
    assert_eq!(
        failure_after("expect no synced settings library"),
        "9: expected the synced settings of the library none, but found font \"system\" at 2026-01-01 12:00:00.000"
    );
    assert_eq!(
        failure_after("expect no synced settings notebook \"Work\""),
        "9: the library has held no notebook \"Work\""
    );
    assert_eq!(
        failure_after("expect synced settings library: font \"system\" at 2026-01-01 12:00:00"),
        "9: expected a time with its milliseconds, as hh:mm:ss.mmm, but found \"12:00:00\""
    );
}

#[test]
fn a_setting_line_that_can_store_nothing_is_refused_on_its_line() {
    let failure_with = |line: &str| {
        let text = format!("{ONE_NOTEBOOK}{line}\nrefresh\n");
        failure_of("refused-setting", &text)
    };

    assert_eq!(
        failure_with("setting colour \"red\""),
        "7: there is no setting named \"colour\""
    );
    assert_eq!(
        failure_with("setting font of notebook \"Work\" \"system\""),
        "7: the library holds no notebook \"Work\""
    );
    assert_eq!(
        failure_with("setting appearance_mode of notebook \"Journal\" \"dark\""),
        "7: the line stores nothing: the library file holds it already, or appearance_mode cannot be held so"
    );
    assert_eq!(
        failure_with("setting text_size 20 changed at 2025-12-30 08:00:00"),
        "7: text_size is stored as a device value, which holds no time it changed at"
    );
    assert_eq!(
        failure_with("on A: setting font \"system\""),
        "7: the scene names no device A"
    );
}

#[test]
fn a_setting_line_among_several_devices_names_one_of_them() {
    let failure_with = |line: &str| {
        let text = format!("devices A B\n{ONE_NOTEBOOK}{line}\non A: refresh\n");
        failure_of("setting-of-a-device", &text)
    };

    assert_eq!(
        failure_with("setting font \"system\""),
        "8: in a scene of several devices a setting line names its device, as in \"on A: setting ...\""
    );
    assert_eq!(
        failure_with("on C: setting font \"system\""),
        "8: the scene names no device C"
    );
}

#[test]
fn a_device_given_a_host_or_an_app_area_is_one_the_scene_names_and_is_given_each_once() {
    let failure_with = |lines: &str| {
        let text = format!("devices A B\n{ONE_NOTEBOOK}{lines}\non A: refresh\n");
        failure_of("place-of-a-device", &text)
    };

    assert_eq!(
        failure_with("host of C ios"),
        "8: the scene names no device C"
    );
    assert_eq!(
        failure_with("app area of C 390 by 844"),
        "8: the scene names no device C"
    );
    assert_eq!(
        failure_with("host of B ios\nhost of B linux desktop"),
        "9: the scene names the device's host already"
    );
    assert_eq!(
        failure_with("app area of B 390 by 844\napp area of B 800 by 600"),
        "9: the scene names the device's app area already"
    );
    let of_one_device = format!("{ONE_NOTEBOOK}host of A ios\nrefresh\n");
    assert_eq!(
        failure_of("place-of-a-device", &of_one_device),
        "7: the scene names no device A"
    );
}
