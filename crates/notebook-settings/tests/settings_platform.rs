use notebook_settings::SettingsPlatform;

#[test]
#[should_panic(expected = "a settings platform has a name")]
fn a_settings_platform_is_never_empty() {
    let _ = SettingsPlatform::new("");
}

#[test]
#[should_panic(expected = "a settings platform is at most 16 of a to z and 0 to 9")]
fn a_settings_platform_is_at_most_16_characters() {
    let _ = SettingsPlatform::new("abcdefghijklmnop0");
}

#[test]
#[should_panic(expected = "a settings platform is at most 16 of a to z and 0 to 9")]
fn a_settings_platform_holds_no_capital() {
    let _ = SettingsPlatform::new("macOS");
}

#[test]
fn a_settings_platform_of_16_characters_is_named_as_given() {
    assert!(SettingsPlatform::new("abcdefghijklmno9").is_named("abcdefghijklmno9"));
}
