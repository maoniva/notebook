use geometry::Size;
use host_test::{TestHost, linux_desktop_state};
use host_test_apps::{LayersApp, RowsChange};
use notebook_test_support::LayerChecks;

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
