use notebook_settings::SettingsPlatform;

#[test]
#[should_panic(expected = "a settings platform has a name")]
fn a_settings_platform_is_never_empty() {
    let _ = SettingsPlatform::new("");
}
