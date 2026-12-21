use crate::fixture::{ALLOW_HINT, Fixture, SMALL_LAYERS, small_workspace};

fn workspace_with_crates_kept_from_the_settings(name: &str) -> Fixture {
    let layers = SMALL_LAYERS
        .replacen(
            "adapters",
            "no-settings = [\"drawing\", \"notebook-view\"]\nadapters",
            1,
        )
        .replacen(
            "\"notebook-model\"]",
            "\"notebook-model\", \"notebook-settings\"]",
            1,
        );
    small_workspace(name)
        .layers(&layers)
        .member("notebook-settings", &[])
        .dependency("notebook-app", "notebook-settings")
}

#[test]
fn crates_kept_from_the_settings_beside_an_app_that_depends_on_them_pass() {
    let outcome = workspace_with_crates_kept_from_the_settings("no_settings_kept")
        .check(&["no-settings", "layer-order"]);

    assert_eq!(outcome.output, "no-settings: ok\nlayer-order: ok\n");
    assert!(outcome.succeeded);
}

#[test]
fn a_crate_kept_from_the_settings_that_depends_on_them_fails_though_they_lie_in_a_lower_layer() {
    let outcome = workspace_with_crates_kept_from_the_settings("no_settings_broken")
        .dependency("notebook-view", "notebook-settings")
        .check(&["layer-order", "no-settings"]);

    assert_eq!(
        outcome.output,
        "layer-order: ok\n\
         no-settings | notebook-view -> notebook-settings | rule 30: notebook-view depends on \
         notebook-settings; layers.toml lists it under no-settings, so it takes values notebook-app makes \
         from the settings in effect\n\
         no-settings: 1 failure\n"
            .to_owned()
            + ALLOW_HINT
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_kept_from_the_settings_whose_tests_depend_on_them_fails() {
    let outcome = workspace_with_crates_kept_from_the_settings("no_settings_in_tests")
        .dev_dependency("drawing", "notebook-settings")
        .check(&["no-settings"]);

    assert!(
        outcome
            .output
            .starts_with("no-settings | drawing -> notebook-settings | rule 30:")
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_crate_kept_from_the_settings_that_is_not_in_the_workspace_fails_the_layers_file() {
    let layers = SMALL_LAYERS.replacen(
        "adapters",
        "no-settings = [\"notebook-drawing\"]\nadapters",
        1,
    );
    let outcome = small_workspace("no_settings_unknown_crate")
        .layers(&layers)
        .check(&["layers-file"]);

    assert!(outcome.output.starts_with(
        "layers-file | notebook-drawing | rule 1: layers.toml lists notebook-drawing, which is not a"
    ));
    assert!(!outcome.succeeded);
}
