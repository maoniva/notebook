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
    for (first, view, size, scale) in [
        (1, "desktop-window", "1200x900", "1"),
        (5, "iphone-screen", "1179x2556", "3"),
    ] {
        let [view_line, context_line, first_frame, frames] = [
            lines[first],
            lines[first + 1],
            lines[first + 2],
            lines[first + 3],
        ];
        assert_eq!(field(view_line, "view"), view, "{report}");
        assert_eq!(field(view_line, "size"), size, "{report}");
        assert_eq!(field(view_line, "scale"), scale, "{report}");
        assert!(
            field(view_line, "display_items").parse::<usize>().unwrap() > 20,
            "the app's frame drew almost nothing: {report}"
        );
        assert!(context_line.starts_with("context: "), "{report}");
        assert!(milliseconds(context_line, "ms") > 0.0, "{report}");
        assert!(first_frame.starts_with("first frame: "), "{report}");
        assert!(frames.starts_with("4 frames: "), "{report}");
        for line in [first_frame, frames] {
            for part in ["main_thread_ms", "graphics_card_ms", "whole_ms"] {
                assert!(milliseconds(line, part) > 0.0, "{part} in {line:?}");
            }
        }
        for part in [
            "main_thread_95th_ms",
            "graphics_card_95th_ms",
            "whole_95th_ms",
        ] {
            assert!(milliseconds(frames, part) > 0.0, "{part} in {frames:?}");
        }
    }
}
