use geometry::Size;
use host_test::{TestHost, linux_desktop_state};
use host_test_apps::{LayersApp, RowsChange};
use notebook_test_support::{
    RunWithEveryLayerOff, ScriptFailure, run_script, run_script_with_every_layer_off,
};

use crate::support::{failure_of, script_path};

const LAYER_PAGE: &str = "controls layer\nhost linux desktop\napp area 400 by 300\n";
const FADE_PAGE: &str = "controls fade\nhost linux desktop\napp area 400 by 300\nlayers on panes\n";

fn run_with_every_layer_off(steps: &str) -> Result<RunWithEveryLayerOff, ScriptFailure> {
    run_script_with_every_layer_off(
        &script_path("every-layer-off"),
        &format!("{LAYER_PAGE}{steps}"),
    )
}

#[test]
fn a_scene_turns_every_kind_of_layer_off() {
    let text = format!(
        "{LAYER_PAGE}layers off every kind\nrefresh\nexpect no layer group\nexpect layer groups covering 0 0 1 by 1\n"
    );

    assert_eq!(
        failure_of("every-kind-off", &text),
        "7: expected other layer groups, but the last frame's say: expect no layer group"
    );
}

#[test]
fn a_scene_turns_the_kinds_of_layer_it_names_off() {
    let covering_during_a_fade = |line: &str, covered: &str| {
        let text = format!(
            "{FADE_PAGE}{line}refresh\nclick at 70 34\nrefresh\nexpect layer groups covering {covered}\n"
        );
        run_script(&script_path("animations-off"), &text)
    };

    assert_eq!(
        covering_during_a_fade("", "20 60 160 by 80, 30 70 140 by 60"),
        Ok(())
    );
    assert_eq!(
        covering_during_a_fade("layers off animations\n", "30 70 140 by 60"),
        Ok(())
    );
}

#[test]
fn a_scene_turns_the_root_s_layer_on_which_the_kit_took_off() {
    let covering = |line: &str, covered: &str| {
        let text = format!("{LAYER_PAGE}{line}refresh\nexpect layer groups covering {covered}\n");
        run_script(&script_path("root-on"), &text)
    };

    assert_eq!(covering("layers on panes\n", "20 60 160 by 80"), Ok(()));
    assert_eq!(
        covering(
            "layers on root, panes\n",
            "20 20 100 by 28, 20 60 160 by 80"
        ),
        Ok(())
    );
    assert_eq!(covering("layers on root\n", "20 20 160 by 120"), Ok(()));
}

#[test]
fn a_kind_of_layer_the_kit_has_on_is_refused_in_the_kinds_turned_on() {
    let text = format!("{LAYER_PAGE}layers on root, overlays\nrefresh\n");

    assert_eq!(
        failure_of("kind-on-already", &text),
        "4: expected a kind of layer the kit has off, root, scrolled content, notebook view or panes, but found \
         \"overlays\""
    );
}

#[test]
fn a_kind_of_layer_there_is_none_of_is_refused() {
    let text = format!("{LAYER_PAGE}layers off sidebars\nrefresh\n");

    assert_eq!(
        failure_of("unknown-kind", &text),
        "4: expected a kind of layer, but found \"sidebars\""
    );
}

#[test]
fn a_script_run_with_every_layer_off_takes_its_steps() {
    assert_eq!(
        run_with_every_layer_off("refresh\nexpect frame\n"),
        Ok(RunWithEveryLayerOff::Taken)
    );
    assert_eq!(
        run_with_every_layer_off("refresh\nexpect no frame\n").map_err(|failure| failure.line),
        Err(5)
    );
}

#[test]
fn a_script_that_expects_layer_groups_is_passed_over_with_every_layer_off() {
    assert_eq!(
        run_with_every_layer_off(
            "refresh\nrepeat 2 times, force frame, expect layer groups covering 0 0 1 by 1\n"
        ),
        Ok(RunWithEveryLayerOff::PassedOver)
    );
}

#[test]
fn a_script_that_expects_kept_images_drawn_again_or_ahead_or_none_is_passed_over_with_every_layer_off()
 {
    for expected in [
        "kept images drawn again \"pane\" piece 0",
        "no kept image drawn again",
        "kept images drawn ahead \"pane\" piece 0 band 1",
        "no kept image drawn ahead",
        "kept images let go \"pane\" piece 0",
        "no kept image let go",
    ] {
        assert_eq!(
            run_with_every_layer_off(&format!("refresh\nexpect {expected}\n")),
            Ok(RunWithEveryLayerOff::PassedOver)
        );
    }
}

#[test]
fn a_script_whose_frames_are_drawn_from_kept_images_is_passed_over_with_every_layer_off() {
    assert_eq!(
        run_with_every_layer_off("frames drawn from kept images\nrefresh\n"),
        Ok(RunWithEveryLayerOff::PassedOver)
    );
}

#[test]
fn a_host_that_draws_from_kept_images_shows_a_layer_that_kept_its_content_number_as_it_was() {
    let images = |from_kept_images| {
        let mut host = TestHost::new(
            LayersApp::new(RowsChange::Coloured),
            linux_desktop_state(Size::new(40.0, 100.0)),
        );
        if from_kept_images {
            host.draw_from_kept_images();
        }
        [(); 2].map(|()| {
            host.force_frame();
            host.last_image().expect("a frame is drawn")
        })
    };

    let [first, second] = images(true);
    let [first_straight_through, second_straight_through] = images(false);
    assert_eq!(first, second);
    assert_eq!(first, first_straight_through);
    assert_ne!(first_straight_through, second_straight_through);
}
