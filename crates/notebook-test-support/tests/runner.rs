use std::path::{Path, PathBuf};

use host_test::TestHost;
use notebook_test_support::{
    StoredImageUpdate, run_script, run_script_on, run_script_with_stored_image_update,
};
use reactive_values::{CheckSwitch, check_switch};

use crate::support::{new_test_folder, remove_kept_library};

const SCENE: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("scripts/{name}.script"))
}

fn failure_of(name: &str, text: &str) -> String {
    let path = script_path(name);
    let failure = run_script(&path, text).expect_err("the script fails");
    remove_kept_library(&failure);
    let message = failure.to_string();
    let prefix = format!("{}:", path.display());
    message
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("the failure {message:?} names the file"))
        .to_owned()
}

#[test]
fn a_script_whose_expectations_hold_passes() {
    let text = format!("{SCENE}refresh\nexpect viewport offset 5849\n");

    assert_eq!(run_script(&script_path("passing"), &text), Ok(()));
}

#[test]
fn a_wrong_expectation_names_the_file_the_line_and_what_differed() {
    let text = format!("{SCENE}\nrefresh\nexpect viewport offset 4180\n");

    assert_eq!(
        failure_of("wrong-offset", &text),
        "7: expected the viewport offset 4180, but it is 5849"
    );
}

#[test]
fn wrong_block_tops_are_shown_beside_the_drawn_ones() {
    let text = format!("{SCENE}refresh\nexpect block tops 4147 4207\n");

    assert_eq!(
        failure_of("wrong-block-tops", &text),
        "6: expected the block tops 4147 4207, but the last frame drew 5715"
    );
}

#[test]
fn wrong_list_numbers_are_shown_beside_the_drawn_ones() {
    let text = "note
  numbered \"One\"
  bullet \"Between\"
  numbered \"Two\"
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
expect list numbers none
";

    assert_eq!(
        failure_of("wrong-list-numbers", text),
        "10: expected the list numbers none, but the last frame drew 1 2"
    );
}

#[test]
fn a_frame_that_was_not_drawn_fails_the_expectation_of_one() {
    let text = format!("{SCENE}refresh\nscroll 1 lines down\nrefresh\nexpect frame\n");

    assert_eq!(
        failure_of("no-frame", &text),
        "8: expected a frame, but the app asked for none"
    );
}

#[test]
fn a_last_step_that_changes_the_frame_without_a_refresh_fails() {
    let text = format!("{SCENE}window gains focus\nrefresh\npress keys for move left\n");

    assert_eq!(
        failure_of("unrefreshed-last-step", &text),
        "7: after the last step, the app asked for a frame that differs from the one on screen, which a driven host \
         presents while nothing happens"
    );
}

#[test]
fn a_last_step_that_asks_for_the_frame_on_screen_passes_without_a_refresh() {
    let text = format!("{SCENE}refresh\npress keys for move left\n");

    assert_eq!(
        run_script(&script_path("unchanged-last-step"), &text),
        Ok(())
    );
}

#[test]
fn a_frame_unlike_its_stored_image_names_both_images() {
    let text = format!("{SCENE}refresh\nexpect frame like small-library-six-clicks-up\n");
    let stored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts/stored-images/small-library-six-clicks-up.png");

    assert_eq!(
        failure_of("unlike-image", &text),
        format!(
            "6: the last frame differs from the stored image {}; it is drawn at \
             {}/drawn-images/small-library-six-clicks-up.png. Run with \
             UPDATE_STORED_IMAGES=unlike-image to store it",
            stored.display(),
            notebook_test_support::worktree_scratch_folder().display()
        )
    );
}

#[test]
fn expect_frame_like_on_a_page_of_controls_fails_before_any_frame_is_drawn() {
    let text =
        "controls form\nhost linux desktop\napp area 340 by 420\nexpect frame like form-page\n";

    assert_eq!(
        failure_of("page-with-no-frame", text),
        "4: expected a frame like form-page, but no frame has been drawn"
    );
}

#[test]
fn a_page_of_controls_unlike_its_stored_image_names_both_images() {
    let text = "controls form\nhost linux desktop\napp area 600 by 400\nrefresh\n\
                expect frame like form-with-one-of-each-under-a-mouse\n";
    let stored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts/stored-images/form-with-one-of-each-under-a-mouse.png");

    assert_eq!(
        failure_of("unlike-page", text),
        format!(
            "5: the last frame differs from the stored image {}; it is drawn at \
             {}/drawn-images/form-with-one-of-each-under-a-mouse.png. Run with \
             UPDATE_STORED_IMAGES=unlike-page to store it",
            stored.display(),
            notebook_test_support::worktree_scratch_folder().display()
        )
    );
}

const FIRST_FRAME_STEPS: &str = "refresh\nexpect frame like small-library-first-frame\n";

#[test]
fn update_stored_images_that_names_no_script_is_refused() {
    let path = script_path("refused-update");
    let text = format!("{SCENE}{FIRST_FRAME_STEPS}");

    let failure = run_script_with_stored_image_update(
        &path,
        &text,
        StoredImageUpdate::from_variable(Some("1")),
    )
    .expect_err("the script fails");
    remove_kept_library(&failure);

    assert_eq!(failure.line, 6);
    assert_eq!(
        failure.message,
        format!(
            "UPDATE_STORED_IMAGES=1 is refused: it names the scripts whose stored images to write, such as \
             UPDATE_STORED_IMAGES=toolbar-shadow,toolbar-bold, and 1 is no script in {}",
            path.parent().expect("a script is in a folder").display()
        )
    );
}

#[test]
fn update_stored_images_writes_only_the_images_of_the_scripts_it_names() {
    let folder = new_test_folder();
    std::fs::create_dir(folder.path().join("stored-images")).expect("the folder is made");
    let named = folder.path().join("named.script");
    let other = folder.path().join("other.script");
    let named_text = format!("{SCENE}refresh\nexpect frame like named-frame\n");
    let other_text = format!("{SCENE}refresh\nexpect frame like other-frame\n");
    std::fs::write(&named, &named_text).expect("the script is written");
    std::fs::write(&other, &other_text).expect("the script is written");
    let update = || StoredImageUpdate::from_variable(Some("named"));

    let named_result = run_script_with_stored_image_update(&named, &named_text, update());
    let other_failure = run_script_with_stored_image_update(&other, &other_text, update())
        .expect_err("the script that is not named compares");
    remove_kept_library(&other_failure);

    assert_eq!(named_result, Ok(()));
    assert!(
        folder
            .path()
            .join("stored-images/named-frame.png")
            .is_file()
    );
    assert!(!folder.path().join("stored-images/other-frame.png").exists());
    assert_eq!(
        other_failure.message,
        format!(
            "there is no stored image {}; it is drawn at {}/drawn-images/other-frame.png. Run with \
             UPDATE_STORED_IMAGES=other to store it",
            folder
                .path()
                .join("stored-images/other-frame.png")
                .display(),
            notebook_test_support::worktree_scratch_folder().display()
        )
    );
}

#[test]
fn a_line_that_is_no_step_is_named_with_its_line() {
    let text = format!("{SCENE}refresh\njump around\n");

    assert_eq!(
        failure_of("unknown-step", &text),
        "6: \"jump around\" is not a step"
    );
}

#[test]
fn a_step_with_a_wrong_value_says_what_it_needs() {
    let text = format!("{SCENE}scroll many lines up\n");

    assert_eq!(
        failure_of("wrong-value", &text),
        "5: expected a number, but found \"many\""
    );
}

#[test]
fn a_default_text_size_that_is_neither_a_number_nor_the_apps_says_what_it_needs() {
    let text = format!("{SCENE}default text size large\nrefresh\n");

    assert_eq!(
        failure_of("wrong-default-text-size", &text),
        "5: expected a whole number of pixels, or \"of the app\", but found \"large\""
    );
}

#[test]
fn a_script_without_a_host_is_refused_at_its_first_step() {
    let text = "library small\napp area 480 by 360\nlaunched at 2026-09-21 14:13:20\n\nrefresh\n";

    assert_eq!(failure_of("no-host", text), "5: the scene names no host");
}

#[test]
fn a_library_file_line_naming_no_saved_file_is_refused_at_its_line() {
    let text = "library file version-3\nhost linux desktop\nrefresh\n";

    assert_eq!(
        failure_of("no-such-library-file", text),
        "1: there is no saved library file named \"version-3\""
    );
}

#[test]
fn a_library_file_line_naming_a_file_of_another_folder_is_refused_at_its_line() {
    let text = "library file ../library-files/version-15\nhost linux desktop\nrefresh\n";

    assert_eq!(
        failure_of("library-file-elsewhere", text),
        "1: there is no saved library file named \"../library-files/version-15\""
    );
}

#[test]
fn a_library_line_with_no_words_after_it_says_what_it_takes() {
    let text = "library\nhost linux desktop\nrefresh\n";

    assert_eq!(
        failure_of("bare-library", text),
        "1: expected the name of a recipe, empty, or file and a saved file's name, but the line ends"
    );
}

#[test]
fn a_scene_that_opens_a_library_file_and_writes_notes_is_refused() {
    let text = "library file version-15\nnote\n  body \"Milk\"\nrefresh\n";

    assert_eq!(
        failure_of("library-file-and-notes", text),
        "4: the scene names a library and writes notes, and a script does one"
    );
}

#[test]
fn a_scene_that_opens_a_library_file_on_several_devices_is_refused() {
    let text = "devices A B\nlibrary file version-15\nhost linux desktop\napp area 480 by 360\n\
                launched at 2026-09-21 14:13:20\non A: refresh\n";

    assert_eq!(
        failure_of("library-file-on-devices", text),
        "6: a script of several devices does not open a saved library file"
    );
}

#[test]
fn a_viewport_anchor_for_a_library_file_is_refused() {
    let text = "library file version-15\nhost linux desktop\napp area 480 by 360\n\
                launched at 2026-09-21 14:13:20\nrefresh\n\
                launch again with the viewport anchor saved at note 1 block 1, 0 pixels below the viewport top\n";

    assert_eq!(
        failure_of("library-file-anchor", text),
        "6: the script gives the library no notebook to save a viewport anchor for"
    );
}

#[test]
fn a_scene_line_after_the_first_step_is_refused() {
    let text = format!("{SCENE}refresh\nhost ios\n");

    assert_eq!(
        failure_of("late-scene", &text),
        "6: \"host ios\" sets the scene, which ends at the first step"
    );
}

#[test]
fn trackpad_input_on_a_host_with_no_trackpad_is_refused() {
    let text = "library small\nhost ios\napp area 480 by 360\nlaunched at 2026-09-21 14:13:20\nrefresh\nfingers down\n";

    assert_eq!(
        failure_of("fingers-on-ios", text),
        "6: a host whose pointer is a finger has no trackpad; pan a finger instead"
    );
}

#[test]
fn a_library_written_in_the_script_opens_with_its_blocks() {
    let text = "note
  large heading \"Groceries\"
  checkbox unchecked \"Eggs\"
  checkbox checked indent 1 \"From the \\\"market\\\"\"
note
  body \"Second note\"
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20

refresh
expect block tops 727
scroll 20 lines up
refresh
expect viewport offset 0
expect block tops 200 258 292
";

    assert_eq!(run_script(&script_path("written-library"), text), Ok(()));
}

#[test]
fn a_note_without_blocks_is_refused() {
    let text = "note\nnote\n  body \"Only block\"\nhost linux desktop\napp area 480 by 360\nlaunched at 2026-09-21 14:13:20\nrefresh\n";

    assert_eq!(
        failure_of("empty-note", text),
        "1: a note holds at least one block"
    );
}

#[test]
fn no_drift_is_checked_only_once_two_frames_are_drawn() {
    let text = format!("{SCENE}refresh\nexpect no drift\n");

    assert_eq!(
        failure_of("drift-one-frame", &text),
        "6: expected no drift, but fewer than two frames have been drawn"
    );
}

#[test]
fn a_repeat_ends_at_the_first_refresh_that_draws_no_frame() {
    let text = format!(
        "{SCENE}refresh\nrepeat until no frame, scroll 1 lines down, refresh, expect viewport offset 0\n"
    );

    assert_eq!(run_script(&script_path("repeat-at-end"), &text), Ok(()));
}

#[test]
fn a_step_that_fails_in_a_repeat_names_its_round() {
    let text = format!(
        "{SCENE}refresh\nrepeat until no frame, scroll 78 pixels up, refresh, expect viewport offset 5771\n"
    );

    assert_eq!(
        failure_of("repeat-round", &text),
        "6: in round 2, expected the viewport offset 5771, but it is 5693"
    );
}

#[test]
fn a_repeat_without_a_refresh_is_refused() {
    let text = format!("{SCENE}repeat until no frame, scroll 1 lines up\n");

    assert_eq!(
        failure_of("repeat-without-refresh", &text),
        "5: the steps to repeat need a refresh, or the repeat never ends"
    );
}

const TWO_HOSTS: &str = "note
  body \"Call the bank\"
host linux desktop, macos desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

#[test]
fn a_script_under_two_hosts_names_the_host_it_failed_under() {
    let text = format!("{TWO_HOSTS}refresh\nexpect scroller moves notebook none\n");

    assert_eq!(
        failure_of("two-hosts", &text),
        "7: on macos desktop: expected the moves of the scroller \"notebook\" none, but the app asked for 74 of 434 for jump"
    );
}

#[test]
fn pressing_the_keys_of_an_action_the_table_lacks_fails_naming_it() {
    let text = format!("{TWO_HOSTS}press keys for move sideways\n");

    assert_eq!(
        failure_of("unknown-action", &text),
        "6: expected the name of an action, but found \"move sideways\""
    );
}

#[test]
fn a_wrong_selection_is_shown_beside_the_selection_there_is() {
    let text = format!(
        "{TWO_HOSTS}press keys for extend selection left\n\
         expect selection from note 1 block 1 offset 13 to note 1 block 1 offset 11\n"
    );

    assert_eq!(
        failure_of("wrong-selection", &text),
        "7: on linux desktop: expected the selection from note 1 block 1 offset 13 to note 1 block 1 offset 11, \
         but it is a selection from note 1 block 1 offset 13 to note 1 block 1 offset 12"
    );
}

fn script_libraries_of_this_process() -> Vec<PathBuf> {
    let prefix = format!("{}-", std::process::id());
    std::fs::read_dir(notebook_test_support::worktree_scratch_folder().join("scripts"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_script_that_passes_leaves_no_library_on_disk() {
    let text = format!("{SCENE}refresh\nexpect viewport offset 5849\n");

    assert_eq!(run_script(&script_path("passing"), &text), Ok(()));
    assert_eq!(script_libraries_of_this_process(), Vec::<PathBuf>::new());
}

#[test]
fn a_script_that_fails_keeps_its_library_and_says_where() {
    let path = script_path("wrong-offset");
    let text = format!("{SCENE}refresh\nexpect viewport offset 4180\n");

    let failure = run_script(&path, &text).expect_err("the script fails");

    let library = failure.kept_library.clone().expect("the library is kept");
    assert!(library.starts_with(notebook_test_support::worktree_scratch_folder().join("scripts")));
    assert!(library.is_file());
    assert_eq!(
        failure.report(),
        format!(
            "{}:6: expected the viewport offset 4180, but it is 5849\nthe script's library is kept at {}",
            path.display(),
            library.display()
        )
    );
    remove_kept_library(&failure);
}

#[test]
fn a_control_that_reads_otherwise_names_what_it_reads() {
    let text = format!(
        "{SCENE}refresh\nexpect text area \"Notebook\" reads nothing\nexpect text area \"Notebook\" reads \"Groceries\"\n"
    );

    assert_eq!(
        failure_of("wrong-value", &text),
        "7: expected text area \"Notebook\" reads \"Groceries\", but it reads nothing"
    );
}

const TWO_DEVICES: &str = "devices A B
note
  body \"Milk\"
host linux desktop
app area 800 by 600
launched at 2026-11-19 09:00:00

on A: refresh
on B: refresh
on A: type \" and bread\"
on A: wait 800 ms
";

#[test]
fn libraries_that_have_not_synced_differ_in_their_rows() {
    let text = format!("{TWO_DEVICES}expect every library holds the same rows\n");

    assert_eq!(
        failure_of("unsynced-rows", &text),
        "12: expected every library to hold the same rows, but A and B differ: note \
         019b76da-a800-7e07-bb5f-79c22407f7e1 holding \
         [019b76da-a800-7413-b269-738e85d8ea4d \"Milk and bread\"] against [019b76da-a800-7413-b269-738e85d8ea4d \"Milk\"]"
    );
}

#[test]
fn a_device_with_something_to_push_has_not_settled() {
    let text = format!("{TWO_DEVICES}expect every device syncs twice with nothing new\n");

    assert_eq!(
        failure_of("unsettled", &text),
        "12: expected every device to sync twice with nothing new, but A's first round took in 0 remote changes and \
         pushed 2 records"
    );
}

#[test]
fn text_no_library_holds_fails_on_the_first_device_without_it() {
    let text =
        format!("{TWO_DEVICES}expect every library holds text \"and bread\" in a live note\n");

    assert_eq!(
        failure_of("missing-text", &text),
        "12: on B: no live note holds the text \"and bread\""
    );
}

#[test]
fn a_scene_asks_for_reduced_motion_once() {
    let text = format!("{SCENE}reduced motion\nreduced motion\nrefresh\n");

    assert_eq!(
        failure_of("reduced-motion-twice", &text),
        "6: the scene names reduced motion already"
    );
}

#[test]
fn a_time_zone_with_no_zone_file_fails_the_script_and_names_the_zone() {
    let in_the_scene = format!("{SCENE}time zone Mars/Olympus_Mons\nrefresh\n");
    let in_a_step = format!("{SCENE}refresh\ntime zone Mars/Olympus_Mons\n");
    let failure =
        "there is no time zone Mars/Olympus_Mons: /usr/share/zoneinfo/Mars/Olympus_Mons: ";

    let scene_failure = failure_of("unknown-time-zone-in-the-scene", &in_the_scene);
    let step_failure = failure_of("unknown-time-zone-in-a-step", &in_a_step);

    assert!(
        scene_failure.starts_with(&format!("5: {failure}")),
        "{scene_failure}"
    );
    assert!(
        step_failure.starts_with(&format!("6: {failure}")),
        "{step_failure}"
    );
}

#[test]
fn a_time_zone_step_takes_no_device() {
    let refused = "12: the time zone is every device's, so its step names no device, as in \"time zone Asia/Tokyo\"";
    let alone = format!("{TWO_DEVICES}on A: time zone Asia/Tokyo\n");
    let repeated = format!("{TWO_DEVICES}on A: repeat 2 times, time zone Asia/Tokyo, refresh\n");

    assert_eq!(
        (
            failure_of("time-zone-on-a-device", &alone),
            failure_of("time-zone-repeated-on-a-device", &repeated),
        ),
        (refused.to_owned(), refused.to_owned())
    );
}

#[test]
fn a_script_that_counts_instructions_takes_its_steps_as_one_that_does_not() {
    let steps = "refresh\nscroll 3 lines up\nrefresh\nexpect viewport offset 5615\n";
    let counted_from_a_step = format!("{SCENE}count instructions from here\n{steps}");
    let counted_from_launch = format!("{SCENE}instructions counted from launch\n{steps}");

    assert_eq!(
        (
            run_script(&script_path("counted-from-a-step"), &counted_from_a_step),
            run_script(&script_path("counted-from-launch"), &counted_from_launch),
        ),
        (Ok(()), Ok(()))
    );
}

#[test]
fn only_a_script_that_counts_instructions_launches_with_the_checks_of_derived_values_off() {
    let scripts = [
        format!("{SCENE}refresh\n"),
        format!("{SCENE}refresh\ncount instructions from here\nrefresh\n"),
        format!("{SCENE}refresh\n"),
        format!("{SCENE}instructions counted from launch\nrefresh\n"),
        format!("{SCENE}repeat 1 times, count instructions from here, refresh\n"),
    ];

    let at_launch_and_after = scripts.map(|text| {
        let mut at_launch = None;
        let path = script_path("derived-value-checks");
        run_script_on(&path, &text, &mut |app, state, _, _| {
            at_launch = Some(check_switch());
            Ok(Some(Box::new(TestHost::new(app, state))))
        })
        .expect("the script passes");
        (at_launch, check_switch())
    });

    let (on, off) = (
        (Some(CheckSwitch::On), CheckSwitch::On),
        (Some(CheckSwitch::Off), CheckSwitch::Off),
    );
    assert_eq!(at_launch_and_after, [on, off, on, off, off]);
}

#[test]
fn a_counted_step_presses_the_control_it_names() {
    let steps = "refresh\nclick list row 1\nrefresh\nexpect caret at note 1 block 1 offset 0\n";
    let scene =
        SCENE.replace("480 by 360", "1200 by 800") + "sidebars at first launch of the app\n";
    let counted = format!("{scene}refresh\ncount instructions from here\n{steps}");

    assert_eq!(run_script(&script_path("counted-press"), &counted), Ok(()));
}

#[test]
fn a_counted_step_that_names_no_control_says_so() {
    let text = format!("{SCENE}refresh\ncount instructions from here\nclick list row 99\n");

    assert_eq!(
        failure_of("counted-press-of-nothing", &text),
        "7: expected list row 99, but the app describes no list row"
    );
}

#[test]
fn a_counted_remote_change_reaches_the_app() {
    let scene = SCENE.replace("library small", "note\n  body \"Eggs\"");
    let text = format!(
        "{scene}refresh\ncount instructions from here\n\
         remote change puts note 1 block 1 text \"Eggs and jam\"\nrefresh\n\
         expect note 1 blocks body \"Eggs and jam\"\n"
    );

    assert_eq!(
        run_script(&script_path("counted-remote-change"), &text),
        Ok(())
    );
}

#[test]
fn a_scene_counts_instructions_from_launch_once() {
    let text = format!(
        "{SCENE}instructions counted from launch\ninstructions counted from launch\nrefresh\n"
    );

    assert_eq!(
        failure_of("counted-from-launch-twice", &text),
        "6: the scene names instructions counted from launch already"
    );
}

const MACOS: &str = "note
  body \"Call the bank\"
host macos desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

#[test]
fn a_scroller_that_shows_a_scroll_bar_fails_the_expectation_of_none() {
    let text = format!("{MACOS}refresh\nexpect scroller notebook shows none\n");

    assert_eq!(
        failure_of("scroll-bar-shown", &text),
        "7: expected the scroller \"notebook\" to show no scroll bar, but it shows one"
    );
}

#[test]
fn drawing_again_before_any_frame_fails() {
    let text = format!("{SCENE}expect drawing again gives the same frame\n");

    assert_eq!(
        failure_of("drawing-again-first", &text),
        "5: expected drawing again to give the same frame, but no frame has been drawn"
    );
}

#[test]
fn drawing_again_after_the_caret_blinked_away_fails_naming_how_much_differs() {
    let text = format!(
        "{SCENE}window gains focus\nrefresh\nwait 600 ms\nexpect drawing again gives the same frame\n"
    );

    assert_eq!(
        failure_of("drawing-again-blinked", &text),
        "8: expected drawing again to give the same frame, but 52 pixels differ"
    );
}

#[test]
fn letting_replies_through_to_a_search_not_held_names_the_searches_held() {
    let text = "note
  body \"Apple pie\"
host linux desktop
app area 1200 by 800
launched at 2026-01-01 12:00:00
sidebars at first launch of the app

refresh
click text field \"Search\"
storage holds replies back
type \"ap\"
storage lets replies through to the search for \"pear\"
";

    assert_eq!(
        failure_of("search-not-held", text),
        "12: no reply to a search for \"pear\" is held back; the searches held back are for \"a\", \"ap\""
    );
}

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
