use drawing::{Colour, DisplayItem};
use geometry::Size;
use host_test::{TestHost, linux_desktop_state};
use host_test_apps::{LayersApp, RowsChange};
use notebook_test_support::LayerChecks;

use crate::other_hosts::LayerCheckSwitch;
use crate::records_against_frame::{frame_changed, run_giving_changed_frames};

fn three_frames_checked(change: RowsChange) -> Result<(), String> {
    let mut host = TestHost::new(
        LayersApp::new(change),
        linux_desktop_state(Size::new(40.0, 100.0)),
    );
    let mut checks = LayerChecks::default();
    (0..3).try_for_each(|_| checks.check(host.force_frame(), &LayersApp::name_of_layer))
}

#[test]
fn a_layer_whose_content_changes_and_whose_content_number_does_not_fails_naming_its_view() {
    assert_eq!(
        three_frames_checked(RowsChange::Coloured),
        Err(
            "the layer `rows` draws other pixels in frame 2 than in the frame before, inside what it covers in both, \
             and its content number did not change"
                .to_owned()
        )
    );
}

#[test]
fn a_layer_that_scrolls_to_more_of_the_same_content_with_one_content_number_passes() {
    assert_eq!(three_frames_checked(RowsChange::Scrolled), Ok(()));
}

#[test]
fn a_frame_composed_from_a_stale_image_fails_naming_the_frame_and_the_layer() {
    assert_eq!(
        three_frames_checked(RowsChange::ColouredOutsideTheCovered),
        Err(
            "frame 2 drawn from kept images differs from the same frame drawn straight through in 3000 pixels, more \
             than the 995 allowed, most of them in the layer `rows`"
                .to_owned()
        )
    );
}

#[test]
fn a_frame_composed_from_a_stale_image_of_a_layer_no_view_declares_names_it_by_its_key() {
    let mut host = TestHost::new(
        LayersApp::new(RowsChange::ColouredOutsideTheCovered),
        linux_desktop_state(Size::new(40.0, 100.0)),
    );
    let mut checks = LayerChecks::default();
    assert_eq!(checks.check(host.force_frame(), &|_| None), Ok(()));

    assert_eq!(
        checks.check(host.force_frame(), &|_| None),
        Err(
            "frame 2 drawn from kept images differs from the same frame drawn straight through in 3000 pixels, more \
             than the 995 allowed, most of them in the layer of no view (key 7)"
                .to_owned()
        )
    );
}

#[test]
fn a_script_fails_at_the_step_that_drew_a_layer_otherwise_with_the_same_content_number() {
    let text = "library small
host linux desktop
app area 480 by 360
layers on notebook view
launched at 2026-09-21 14:13:20
refresh
force frame
force frame
";
    let glyphs_red_in_the_second_frame = |number, frame: &_| {
        if number != 2 {
            return Clone::clone(frame);
        }
        frame_changed(frame, |item| {
            Some(match item {
                DisplayItem::GlyphRun(run) => {
                    let mut red = run.clone();
                    red.colour = Colour::opaque(200, 0, 0);
                    DisplayItem::GlyphRun(red)
                }
                other => other.clone(),
            })
        })
    };

    assert_eq!(
        run_giving_changed_frames("red-glyphs", text, glyphs_red_in_the_second_frame, LayerCheckSwitch::On),
        Err(
            "7: the layer `notebook view` draws other pixels in frame 2 than in the frame before, inside what it \
             covers in both, and its content number did not change"
                .to_owned()
        )
    );
}

#[test]
fn a_layer_that_no_view_declares_is_named_by_its_key() {
    let mut host = TestHost::new(
        LayersApp::new(RowsChange::Coloured),
        linux_desktop_state(Size::new(40.0, 100.0)),
    );
    let mut checks = LayerChecks::default();
    assert_eq!(checks.check(host.force_frame(), &|_| None), Ok(()));

    assert_eq!(
        checks.check(host.force_frame(), &|_| None),
        Err(
            "the layer of no view (key 7) draws other pixels in frame 2 than in the frame before, inside \
             what it covers in both, and its content number did not change"
                .to_owned()
        )
    );
}
