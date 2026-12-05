use notebook_app::APP_IDENTIFIER;
use notebook_graphite_comparison::compare_engine;
use notebook_test_support::{Recipe, ScratchFolder, make_generated_library};

#[cfg(any(feature = "vulkan", feature = "metal"))]
const ENGINE: &str = "Ganesh";
#[cfg(not(any(feature = "vulkan", feature = "metal")))]
const ENGINE: &str = "Graphite";

fn field<'a>(line: &'a str, name: &str) -> &'a str {
    line.split(' ')
        .find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("no {name} in {line:?}"))
}

fn milliseconds(line: &str, name: &str) -> f64 {
    field(line, name).parse().unwrap()
}

#[test]
fn the_comparison_draws_the_app_s_real_frame_in_each_view_and_reports_each_part_of_its_time() {
    let folder = ScratchFolder::new("graphite-comparison").unwrap();
    let library_file = folder.path().join("small.sqlite");
    make_generated_library(&Recipe::SMALL, &library_file).unwrap();
    let mut report = Vec::new();

    compare_engine(&library_file, 4, &mut report).unwrap();

    let report = String::from_utf8(report).unwrap();
    let lines: Vec<&str> = report.lines().collect();
    assert_eq!(lines.len(), 9, "{report}");
    assert_eq!(field(lines[0], "engine"), ENGINE);
    assert!(lines[0].contains(" device=\""), "{report}");
    assert_view_reported(&lines[1..5], "desktop-window", "1200x900", "1");
    assert_view_reported(&lines[5..9], "iphone-screen", "1179x2556", "3");
}

fn assert_view_reported(lines: &[&str], view: &str, size: &str, scale: &str) {
    let [view_line, context_line, first_frame, frames] = lines else {
        panic!("not four lines for {view}: {lines:?}");
    };
    assert_eq!(field(view_line, "view"), view, "{lines:?}");
    assert_eq!(field(view_line, "size"), size, "{lines:?}");
    assert_eq!(field(view_line, "scale"), scale, "{lines:?}");
    assert!(
        field(view_line, "display_items").parse::<usize>().unwrap() > 20,
        "the app's frame drew almost nothing: {lines:?}"
    );
    assert!(context_line.starts_with("context: "), "{lines:?}");
    assert!(milliseconds(context_line, "ms") > 0.0, "{lines:?}");
    assert!(first_frame.starts_with("first frame: "), "{lines:?}");
    assert!(frames.starts_with("4 frames: "), "{lines:?}");
    for (line, part) in [first_frame, frames].into_iter().flat_map(|line| {
        ["main_thread_ms", "graphics_card_ms", "whole_ms"].map(|part| (line, part))
    }) {
        assert!(milliseconds(line, part) > 0.0, "{part} in {line:?}");
    }
    for part in [
        "main_thread_95th_ms",
        "graphics_card_95th_ms",
        "whole_95th_ms",
    ] {
        assert!(milliseconds(frames, part) > 0.0, "{part} in {frames:?}");
    }
}

#[test]
fn the_comparison_refuses_a_library_in_a_protected_data_folder_and_leaves_it_alone() {
    let folder = ScratchFolder::new("graphite-comparison").unwrap();
    let data_folder = folder.path().join("share").join(APP_IDENTIFIER);
    std::fs::create_dir_all(&data_folder).unwrap();
    let library_file = data_folder.join("library.sqlite");
    std::fs::write(&library_file, b"real notes").unwrap();
    let mut report = Vec::new();

    let refused = compare_engine(&library_file, 4, &mut report).unwrap_err();

    assert!(
        refused.contains(APP_IDENTIFIER),
        "the refusal names no protected data folder: {refused}"
    );
    assert_eq!(std::fs::read(&library_file).unwrap(), b"real notes");
    assert_eq!(report, b"");
}

#[test]
fn the_comparison_times_nothing_when_the_library_never_opens() {
    let folder = ScratchFolder::new("graphite-comparison").unwrap();
    let library_file = folder.path().join("not-a-library.sqlite");
    std::fs::write(&library_file, b"these bytes are no SQLite file").unwrap();
    let mut report = Vec::new();

    let failed = compare_engine(&library_file, 4, &mut report).unwrap_err();

    assert!(
        failed.contains("did not open"),
        "the failure does not say the library did not open: {failed}"
    );
    assert_eq!(String::from_utf8(report).unwrap(), "");
}
