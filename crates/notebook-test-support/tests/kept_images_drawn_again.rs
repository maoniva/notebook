use drawing::{Colour, DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use host_contract::Frame;

use crate::other_hosts::LayerCheckSwitch;
use crate::records_against_frame::run_giving_changed_frames;
use crate::support::failure_of;

const LAYER_PAGE: &str = "controls layer
host linux desktop
app area 400 by 300
";

const NOTEBOOK: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

#[test]
fn other_kept_images_than_those_drawn_again_fail_the_step_which_names_those_that_were() {
    let text = format!("{LAYER_PAGE}refresh\nexpect kept images drawn again \"pane\" piece 0\n");

    assert_eq!(
        failure_of("other-kept-images", &text),
        "5: expected kept images drawn again \"pane\" piece 0, but the last frame had kept images drawn again \
         \"column\" piece 0, \"pane\" piece 0"
    );
}

#[test]
fn a_kept_image_drawn_again_fails_the_expectation_of_none_which_names_it() {
    let text = format!("{NOTEBOOK}refresh\nexpect no kept image drawn again\n");

    assert_eq!(
        failure_of("a-kept-image-drawn-again", &text),
        "6: expected no kept image drawn again, but the last frame had kept images drawn again \
         \"notebook\" piece 0, \"notebook view\" piece 0 band 0, \"notebook\" piece 4"
    );
}

#[test]
fn a_later_stretch_s_part_of_the_root_is_named_by_its_stretch() {
    let text = "note
  body \"Lunch with Sam on March 14 at noon.\"
host ios
app area 390 by 844
launched at 2026-11-19 09:00:00

covered insets 50 0 34 0
refresh
expect surfaces 2
expect no kept image drawn again
";

    assert_eq!(
        failure_of("kept-images-of-two-stretches", text),
        "10: expected no kept image drawn again, but the last frame had kept images drawn again \
         \"notebook\" piece 0, \"notebook view\" piece 0, \"strip bottom fade\" piece 0, \
         \"root, stretch 2\" piece 3"
    );
}

#[test]
fn kept_images_expected_of_a_frame_that_only_composed_them_fail_the_step() {
    let text = format!(
        "{LAYER_PAGE}refresh\nforce frame\nexpect no kept image drawn again\n\
         expect kept images drawn again \"column\" piece 0\n"
    );

    assert_eq!(
        failure_of("only-composed", &text),
        "7: expected kept images drawn again \"column\" piece 0, but the last frame had no kept image drawn again"
    );
}

#[test]
fn kept_images_expected_before_any_frame_is_drawn_from_them_fail_the_step() {
    let after_a_launch =
        format!("{NOTEBOOK}refresh\nlaunch again\nexpect no kept image drawn again\n");

    assert_eq!(
        [
            failure_of(
                "page-with-no-frame-of-kept-images",
                &format!("{LAYER_PAGE}expect no kept image drawn again\n")
            ),
            failure_of("launched-again-with-no-frame", &after_a_launch),
        ],
        [
            "4: expected no kept image drawn again, but no frame has been drawn from kept images",
            "7: expected no kept image drawn again, but no frame has been drawn from kept images",
        ]
    );
}

#[test]
fn a_run_without_the_layer_checks_fails_the_step_and_says_so() {
    let text = format!("{NOTEBOOK}refresh\nexpect no kept image drawn again\n");

    assert_eq!(
        run_giving_changed_frames(
            "no-layer-checks",
            &text,
            |_, frame| frame.clone(),
            LayerCheckSwitch::Off
        ),
        Err(
            "6: expected no kept image drawn again, but this run has no layer checks, which draw each \
             frame from kept images"
                .to_owned()
        )
    );
}

#[test]
fn a_script_that_counts_instructions_fails_the_step_and_says_that_its_layer_checks_are_off() {
    let text = format!(
        "{LAYER_PAGE}refresh\ncount instructions from here\nforce frame\nexpect no kept image drawn again\n"
    );

    assert_eq!(
        failure_of("counting-instructions", &text),
        "7: expected no kept image drawn again, but the layer checks, which draw each frame from kept images, are off \
         in a script that counts instructions"
    );
}

#[test]
fn a_page_of_controls_draws_every_kept_image_again_at_another_scale_of_the_screen() {
    let text = format!(
        "{LAYER_PAGE}refresh\nscreen scale changes to 2\nrefresh\nexpect no kept image drawn again\n"
    );

    assert_eq!(
        failure_of("page-at-another-scale", &text),
        "7: expected no kept image drawn again, but the last frame had kept images drawn again \"column\" piece 0, \
         \"pane\" piece 0"
    );
}

#[test]
fn each_device_of_a_script_of_several_has_its_own_kept_images() {
    let text = "devices A B
note
  body \"Lunch\"
host linux desktop
app area 480 by 360
launched at 2026-01-01 12:00:00

on A: refresh
on B: refresh
on A: force frame
on A: expect no kept image drawn again
on B: expect no kept image drawn again
";

    assert_eq!(
        failure_of("kept-images-of-devices", text),
        "12: on B: expected no kept image drawn again, but the last frame had kept images \
         drawn again \"notebook\" piece 0, \"notebook view\" piece 0 band 0, \"notebook\" piece 4"
    );
}

#[test]
fn a_kept_image_s_layer_is_named_in_quotes() {
    let text = format!("{LAYER_PAGE}expect kept images drawn again pane piece 0\n");

    assert_eq!(
        failure_of("unquoted-layer", &text),
        "4: expected the name of a layer in quotes, such as \"pane\", but found pane"
    );
}

fn with_a_tall_layer_moved_up_by_200_in_each_frame_after_the_first(
    number: usize,
    frame: &Frame,
) -> Frame {
    let covered = Rect::new(Point::new(0.0, 0.0), Size::new(20.0, 3000.0));
    let mut fill = DisplayList::new();
    fill.push(DisplayItem::FillRect {
        rect: covered,
        colour: Colour::opaque(200, 0, 0),
    });
    let layer = Layer {
        key: 7,
        content_number: 1,
        covered,
    };
    let up = if number == 1 { 0.0 } else { -200.0 };
    let mut changed = frame.clone();
    changed.display_list.push(DisplayItem::Group(
        Group::new(fill).layered(layer).moved(Vector::new(0.0, up)),
    ));
    changed
}

#[test]
fn the_bands_of_a_layer_larger_than_the_frame_are_named_by_their_numbers_drawn_again_and_ahead() {
    let run = |steps: &str| {
        run_giving_changed_frames(
            "bands-of-a-tall-layer",
            &format!("{NOTEBOOK}refresh\nforce frame\n{steps}"),
            with_a_tall_layer_moved_up_by_200_in_each_frame_after_the_first,
            LayerCheckSwitch::On,
        )
    };

    assert_eq!(
        run(
            "expect kept images drawn again \"no view (key 7)\" piece 0 band 2\n\
             expect kept images drawn ahead \"no view (key 7)\" piece 0 band 3\n\
             force frame\n\
             expect no kept image drawn again\n\
             expect no kept image drawn ahead\n"
        ),
        Ok(())
    );
    assert_eq!(
        run("expect no kept image drawn ahead\n"),
        Err(
            "7: expected no kept image drawn ahead, but the last frame had kept images drawn ahead \
             \"no view (key 7)\" piece 0 band 3"
                .to_owned()
        )
    );
}

#[test]
fn other_kept_images_than_those_a_memory_warning_let_go_of_fail_the_step_which_names_those_it_did()
{
    let text = format!(
        "{NOTEBOOK}refresh\nscroll 800 pixels up\nrefresh\nexpect no kept image let go\nmemory warning\n\
         expect no kept image let go\n"
    );

    assert_eq!(
        failure_of("let-go-on-a-memory-warning", &text),
        "10: expected no kept image let go, but the last frame had kept images let go \"notebook view\" piece 0 band 0, \
         \"notebook view\" piece 0 band -5"
    );
}
