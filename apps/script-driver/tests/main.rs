//! Tests of the driver, run as a process with no display, so each one ends before a window would open.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPTS_FOLDER: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/notebook-test-support/scripts"
);

fn new_output_folder(name: &str) -> PathBuf {
    let folder = notebook_test_support::worktree_scratch_folder()
        .join("tests/notebook-script-driver")
        .join(format!("{}-{name}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("the old output folder is removed");
    }
    folder
}

fn run_driver(arguments: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_notebook-script-driver"))
        .args(arguments)
        .env_clear()
        .output()
        .expect("the driver runs")
}

fn assert_not_run(script: &Path, output_folder_name: &str, reason: &str) {
    let output_folder = new_output_folder(output_folder_name);

    let output = run_driver(&[script, &output_folder]);

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{}: not run: {reason}\n", script.display())
    );
    assert!(!output_folder.exists());
}

fn assert_script_written_for_linux_rather_than_a_stored_ios_one_not_run(name: &str, step: &str) {
    let script_folder = new_output_folder(&format!("{name}-script"));
    std::fs::create_dir_all(&script_folder).expect("the script's folder is made");
    let script = script_folder.join(format!("{name}.script"));
    std::fs::write(
        &script,
        format!(
            "library small\nhost linux desktop\napp area 1200 by 800\nlaunched at 2026-11-22 09:00:00\n\nrefresh\n{step}\n"
        ),
    )
    .expect("the script is written");

    assert_not_run(
        &script,
        name,
        &format!("the script's step \"{step}\" is one only the test host can take"),
    );
    std::fs::remove_dir_all(&script_folder).expect("the script's folder is removed");
}

#[test]
fn a_script_for_another_host_is_not_run_and_says_so() {
    assert_not_run(
        &Path::new(SCRIPTS_FOLDER).join("no-caret-drawn-when-host-draws.script"),
        "another-host",
        "the script runs under the host abilities of ios, which this host does not have",
    );
}

#[test]
fn a_script_on_a_page_of_the_kits_controls_is_not_run_and_says_so() {
    assert_not_run(
        &Path::new(SCRIPTS_FOLDER).join("dialog-asks-for-a-name.script"),
        "controls-page",
        "the script runs on a page of the kit's controls, which only the test host shows",
    );
}

#[test]
fn a_linux_script_with_a_finger_step_is_not_run_as_one_only_the_test_host_takes() {
    assert_script_written_for_linux_rather_than_a_stored_ios_one_not_run(
        "finger-step",
        "finger down at 1100 780",
    );
}

#[test]
fn places_says_why_a_scene_silent_on_it_is_not_run_after_a_script_that_cannot_be_read() {
    let folder = new_output_folder("places");
    std::fs::create_dir_all(&folder).expect("the scripts' folder is made");
    let unread = folder.join("unread.script");
    std::fs::write(&unread, "nonsense\n").expect("the script is written");
    let silent = folder.join("silent.script");
    std::fs::write(
        &silent,
        "library small\nhost linux desktop\napp area 1200 by 800\nlaunched at 2026-11-22 09:00:00\n\n\
         finger down at 1100 780\n",
    )
    .expect("the script is written");

    let output = run_driver(&[Path::new("places"), &unread, &silent]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "scene-does-not-say {}: the script's step \"finger down at 1100 780\" is one only the test host can \
             take\n",
            silent.display()
        )
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "notebook-script-driver: {}:1: \"nonsense\" is not a step\n",
            unread.display()
        )
    );
    std::fs::remove_dir_all(&folder).expect("the scripts' folder is removed");
}

#[test]
fn a_linux_script_tapping_a_control_is_not_run_as_one_only_the_test_host_takes() {
    assert_script_written_for_linux_rather_than_a_stored_ios_one_not_run(
        "tap-a-control",
        "tap button \"Bold\"",
    );
}

#[test]
fn a_linux_script_putting_a_finger_down_on_a_control_is_not_run_as_one_only_the_test_host_takes() {
    assert_script_written_for_linux_rather_than_a_stored_ios_one_not_run(
        "finger-down-on-a-control",
        "finger down on button \"Bold\"",
    );
}

#[test]
fn a_script_kept_on_the_test_host_is_not_run_and_says_so() {
    let output_folder = new_output_folder("kept-on-the-test-host");
    let script = Path::new(SCRIPTS_FOLDER).join("scroll-large-library-to-start.script");

    let output = run_driver(&[&script, &output_folder]);

    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!(
            "{}: not run: the script's scene keeps it on the test host\n",
            script.display()
        )
    );
    assert!(!output_folder.exists());
}

#[test]
fn a_script_asking_for_reduced_motion_is_not_run_and_says_so() {
    assert_not_run(
        &Path::new(SCRIPTS_FOLDER)
            .join("sidebars-open-and-close-at-once-with-reduced-motion.script"),
        "reduced-motion",
        "the script's scene asks for reduced motion, which this host's preferences do not set",
    );
}

#[test]
fn the_driver_takes_one_script_and_an_output_folder() {
    let output = run_driver(&[Path::new("one.script")]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: usage: notebook-script-driver <script> <output-folder>, or trace <scroll> app \
         <library-file> <trace-file>, or trace <scroll> native <generated-library> <trace-file>, or compare \
         <app-trace> <native-trace> <budget>=<limit>..., or frames <trace-file> <budget>=<limit>..., or menus \
         <trace-file>..., or type \
         <library-file> <log-file>, or places <script>...\n"
    );
}

#[test]
fn the_driver_refuses_an_unknown_option_rather_than_take_it_for_a_script() {
    let output_folder = new_output_folder("unknown-option");

    let output = run_driver(&[Path::new("--help"), &output_folder]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "unknown option --help; usage: notebook-script-driver <script> <output-folder>, or trace <scroll> app \
         <library-file> <trace-file>, or trace <scroll> native <generated-library> <trace-file>, or compare \
         <app-trace> <native-trace> <budget>=<limit>..., or frames <trace-file> <budget>=<limit>..., or menus \
         <trace-file>..., or type \
         <library-file> <log-file>, or places <script>...\n"
    );
    assert!(!output_folder.exists());
}

const SCROLL_TRACES_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/scroll-traces");

#[test]
fn comparing_two_traces_of_a_drag_names_where_they_differ() {
    let folder = Path::new(SCROLL_TRACES_FOLDER);

    let output = run_driver(&[
        Path::new("compare"),
        &folder.join("app-drag-towards-the-end.txt"),
        &folder.join("native-drag-towards-the-end.txt"),
        Path::new("mac-scrolling-bounce-drawn-within=1"),
        Path::new("mac-scrolling-late-frames-beyond-the-native-view=1"),
        Path::new("mac-scrolling-frames-drawing-no-blocks=0"),
    ]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "app: 4 inputs, 3 frames, 1 of 2 frames after input late for a refresh every 16.67 ms (50.0 %), 1 refreshes \
         missed; past the start 0.0 points, past the end 0.0 points; the length that scrolls changed 0 times\n\
         native view: 4 inputs, 4 frames, 0 of 4 frames after input late for a refresh every 16.67 ms (0.0 %), 0 \
         refreshes missed; past the start 0.0 points, past the end 6.0 points; the length that scrolls changed 0 \
         times\n\
         frames late after input: 1 in the app and 0 in the native view, within the Mac budget of 1 more\n\
         - the scroll view's offset differs after 1 of 4 inputs, by up to 6.0 points; first after input 4, where the \
         app had moved 30.0 points since the first input and the native view 36.0\n\
         - no bounce at the end in the app: the native view went 6.0 points past it\n\
         - 1 of 2 frames after input were late for the display's refresh (every 16.7 ms) in the app, missing 1 \
         refreshes, and 0 of 4 in the native view\n"
    );
}

#[test]
fn a_comparison_missing_one_of_the_mac_s_budgets_is_refused_naming_it() {
    let folder = Path::new(SCROLL_TRACES_FOLDER);

    let output = run_driver(&[
        Path::new("compare"),
        &folder.join("app-drag-towards-the-end.txt"),
        &folder.join("native-drag-towards-the-end.txt"),
        Path::new("mac-scrolling-late-frames-beyond-the-native-view=1"),
        Path::new("mac-scrolling-frames-drawing-no-blocks=0"),
    ]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: no limit was given for the budget mac-scrolling-bounce-drawn-within\n"
    );
}

#[test]
fn a_trace_of_a_scroll_with_no_name_it_knows_is_refused_before_a_window_opens() {
    let output = run_driver(&[
        Path::new("trace"),
        Path::new("a-spin"),
        Path::new("native"),
        Path::new("large"),
        &notebook_test_support::worktree_scratch_folder()
            .join("tests/notebook-script-driver/never-written.txt"),
    ]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: no scroll is called a-spin; the scrolls are trackpad-drag, wheel, past-the-start, \
         past-the-end, scroll-bar-drag, selection-past-the-end, selection-past-the-start, selection-held-past-the-end, \
         notebook-view-scroll, note-list-scroll, typing, first-use, menu-openings, scenario-notebook-scroll, \
         scenario-note-list-scroll, scenario-sidebars, scenario-toolbar-fade, scenario-typing and by-hand\n"
    );
}

#[test]
fn the_openings_of_a_menu_over_two_traces_are_reported_with_the_first_of_each_apart() {
    let trace = Path::new(SCROLL_TRACES_FOLDER).join("menu-openings.txt");

    let output = run_driver(&[Path::new("menus"), &trace, &trace]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "first openings: 2\n\
         \x20 shown after: median 40.0 ms, from 40.0 to 40.0\n\
         \x20 refreshes missed opening: 6, at most 3 in one\n\
         \x20 gone after: median 24.0 ms, from 24.0 to 24.0\n\
         \x20 refreshes missed closing: 0, at most 0 in one\n\
         later openings: 2\n\
         \x20 shown after: median 14.0 ms, from 14.0 to 14.0\n\
         \x20 refreshes missed opening: 0, at most 0 in one\n\
         \x20 gone after: median 12.0 ms, from 12.0 to 12.0\n\
         \x20 refreshes missed closing: 0, at most 0 in one\n\
         at rest before them: 0 of 4 refreshes missed\n\
         A time to the kit's menu ends at the commit of its frame, up to a refresh before the screen shows it, and a \
         time to the platform's when the window server lists its window. The refreshes missed are the main thread's, \
         not frames of the menu's own: they leave out a frame of the kit's that the graphics card finished late \
         or lost, and any stutter in the platform's own animation.\n"
    );
}

fn assert_menus_refused(trace: &Path, why: &str) {
    let output = run_driver(&[Path::new("menus"), trace]);

    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.starts_with(&format!("notebook-script-driver: {why}")),
        "{said}"
    );
}

#[test]
fn a_trace_in_which_no_menu_was_opened_is_no_result() {
    let trace = Path::new(SCROLL_TRACES_FOLDER).join("app-drag-towards-the-end.txt");

    assert_menus_refused(
        &trace,
        &format!("no menu was opened in {}\n", trace.display()),
    );
}

#[test]
fn a_trace_in_which_no_menu_showed_is_no_result() {
    let folder = new_output_folder("no-menu-showed");
    std::fs::create_dir_all(&folder).expect("the trace's folder is made");
    let trace = folder.join("trace.txt");
    std::fs::write(&trace, "menu 12.000 asked\nmenu 61.000 dismissed\n")
        .expect("the trace is written");

    assert_menus_refused(
        &trace,
        &format!("no menu that was asked for showed in {}\n", trace.display()),
    );
    std::fs::remove_dir_all(&folder).expect("the trace's folder is removed");
}

#[test]
fn a_trace_of_menus_that_is_not_there_is_named() {
    let missing = Path::new(SCROLL_TRACES_FOLDER).join("missing.txt");

    assert_menus_refused(&missing, &format!("{} cannot be read: ", missing.display()));
}

#[test]
fn menus_with_no_trace_prints_the_usage() {
    let output = run_driver(&[Path::new("menus")]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_trace_of_menus_in_the_native_text_view_is_refused_since_it_has_none() {
    let output =
        run_driver(&["trace", "menu-openings", "native", "large", "never-written"].map(Path::new));

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: the native text view has no menu for menu-openings to open\n"
    );
}

#[test]
fn a_trace_with_menus_neither_the_platforms_nor_the_kits_is_refused() {
    let output = Command::new(env!("CARGO_BIN_EXE_notebook-script-driver"))
        .args([
            "trace",
            "menu-openings",
            "app",
            "never-read",
            "never-written",
        ])
        .env_clear()
        .env("NOTEBOOK_TRACED_MENUS", "drawn")
        .output()
        .expect("the driver runs");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "notebook-script-driver: NOTEBOOK_TRACED_MENUS is drawn, and the menus are the platform's or the kit's\n"
    );
}

#[test]
fn typing_into_or_tracing_a_library_file_in_the_apps_own_data_folder_is_refused_and_makes_nothing()
{
    let folder = new_output_folder("protected-data-folder");
    let stand_in_data_folder = folder.join("share/com.maoniva.notebook");
    let library_file = stand_in_data_folder.join("library.sqlite");
    let log_file = folder.join("typing.log");

    let typing = run_driver(&[Path::new("type"), &library_file, &log_file]);
    let tracing = run_driver(&[
        Path::new("trace"),
        Path::new("by-hand"),
        Path::new("app"),
        &library_file,
        &folder.join("trace.txt"),
    ]);

    let refusal = format!(
        "notebook-script-driver: {} lies in com.maoniva.notebook, a protected data folder, where no measuring \
         program reads or writes\n",
        library_file.display()
    );
    assert_eq!(
        (
            typing.status.code(),
            String::from_utf8_lossy(&typing.stderr)
        ),
        (Some(1), refusal.clone().into())
    );
    assert_eq!(
        (
            tracing.status.code(),
            String::from_utf8_lossy(&tracing.stderr)
        ),
        (Some(1), refusal.into())
    );
    assert!(!folder.exists());
}

fn run_script_on_libraries_made_once(script: &Path, libraries_folder: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_notebook-script-driver"))
        .args([script, &new_output_folder("libraries-made-once-output")])
        .env_clear()
        .env("NOTEBOOK_GENERATED_LIBRARIES_FOLDER", libraries_folder)
        .output()
        .expect("the driver runs");
    assert_eq!(output.status.code(), Some(1));
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_script_runs_on_a_copy_of_its_library_made_once_for_the_run_and_fails_when_there_is_none() {
    let folder = new_output_folder("libraries-made-once");
    let script = Path::new(SCRIPTS_FOLDER).join("small-library-first-frame.script");
    let small_library = folder.join("small.sqlite");

    let missing_library_output = run_script_on_libraries_made_once(&script, &folder);
    notebook_test_support::make_generated_library(
        &notebook_test_support::Recipe::SMALL,
        &small_library,
    )
    .expect("the small library is made");
    let made_once = std::fs::read(&small_library).expect("the small library is read");
    let copied_library_output = run_script_on_libraries_made_once(&script, &folder);

    assert_eq!(
        missing_library_output,
        format!(
            "{}:8: the library cannot be made: {}: No such file or directory (os error 2)\n",
            script.display(),
            small_library.display()
        )
    );
    assert!(
        copied_library_output.starts_with(&format!(
            "{}:8: the window cannot be opened",
            script.display()
        )),
        "{copied_library_output}"
    );
    assert_eq!(
        std::fs::read(&small_library).expect("the small library is read"),
        made_once
    );
}

#[test]
fn a_library_made_once_in_the_apps_own_data_folder_is_refused() {
    let folder = new_output_folder("libraries-made-once-protected");
    let stand_in_data_folder = folder.join("share/com.maoniva.notebook");
    let script = Path::new(SCRIPTS_FOLDER).join("small-library-first-frame.script");

    let output = run_script_on_libraries_made_once(&script, &stand_in_data_folder);

    assert_eq!(
        output,
        format!(
            "{}:8: the library cannot be made: {} is inside an app's data folder, where a generated library is \
             never written\n",
            script.display(),
            stand_in_data_folder.join("small.sqlite").display()
        )
    );
}
