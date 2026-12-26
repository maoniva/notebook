use crate::fixture::Fixture;

const SCENARIOS: [&str; 6] = [
    "strip-pan",
    "notebook-scroll",
    "note-list-scroll",
    "toolbar-fade",
    "spinner",
    "typing",
];

struct PostedSection {
    label: &'static str,
    kind: &'static str,
    frames: usize,
    drawing_ms: &'static str,
    bytes_kept: u64,
}

const fn measured(label: &'static str, drawing_ms: &'static str) -> PostedSection {
    PostedSection {
        label,
        kind: "app",
        frames: 100,
        drawing_ms,
        bytes_kept: 1_000_000,
    }
}

fn post(switches: &str, problems: &str, sections: &[PostedSection]) -> String {
    let sections: Vec<String> = sections
        .iter()
        .map(|section| {
            let frame = format!(
                "[16.000,\"input\",0.100,2.000,1.000,null,null,null,{}]",
                section.drawing_ms
            );
            let kept = format!("[0,0,3,{}]", section.bytes_kept);
            format!(
                "{{\"label\":\"{}\",\"kind\":\"{}\",\"frame_columns\":[\"at_ms\",\"cause\",\"events_ms\",\
                 \"app_part_ms\",\"drawing_on_main_thread_ms\",\"layout_pass_ms\",\"tick_ms\",\"refresh_ms\",\
                 \"drawing_ms\"],\"frames\":[{}],\"kept_image_columns\":[\"drawn_again\",\"drawn_ahead\",\
                 \"only_composed\",\"bytes_kept\"],\"kept_images\":[null{}]}}",
                section.label,
                section.kind,
                vec![frame; section.frames].join(","),
                format!(",{kept}").repeat(section.frames.saturating_sub(1)),
            )
        })
        .collect();
    format!(
        "{{\"layer_switches\":\"{switches}\",\"problems\":[{problems}],\"sections\":[{}]}}",
        sections.join(",")
    )
}

fn every_scenario(drawing_ms: &'static str) -> Vec<PostedSection> {
    SCENARIOS
        .into_iter()
        .map(|scenario| measured(scenario, drawing_ms))
        .collect()
}

fn with_three_posts_each_way(name: &str) -> Fixture {
    let mut fixture = Fixture::new(name);
    for (way, switches, drawings) in [
        ("on", "--layers-on panes", ["4.000", "4.400", "4.100"]),
        ("off", "--layers-off panes", ["9.000", "8.000", "8.500"]),
    ] {
        for (number, drawing_ms) in (1..).zip(drawings) {
            fixture = fixture.file(
                &format!("posts/{way}-{number}.json"),
                &post(switches, "", &every_scenario(drawing_ms)),
            );
        }
    }
    fixture
}

const TABLE_HEAD: &str = "\
| Scenario | Switches of the runs with layers off | Drawing with layers on, 95 in 100, ms | With them off | Spread | With layers on it is | Whole refreshes long frames took, on and off | Most kept, on and off, MB |
|---|---|---|---|---|---|---|---|
";

#[test]
fn the_table_of_the_measuring_build_s_posts_holds_every_scenario_but_a_sidebar_sliding() {
    let fixture = with_three_posts_each_way("layer_scenario_posts_table");

    let outcome = fixture.layer_scenarios(&["--posts", "posts"]);

    let times = "| `--layers-off panes` | 4.10 (4.00, 4.40, 4.10) | 8.50 (9.00, 8.00, 8.50) | 1.00 | faster by 4.40 \
                 | 0, 0, 0 and 0, 0, 0 | 1.0 and 1.0 |\n";
    let rows = [
        "The strip's pan",
        "The notebook view's scroll",
        "The note list's scroll",
        "The toolbar's fade",
        "A spinner over a still screen",
        "Typing in a note",
    ]
    .map(|shown_as| format!("| {shown_as} {times}"))
    .concat();
    assert_eq!(
        outcome.output,
        format!("{TABLE_HEAD}{rows}\nTable: posts/table.md\n")
    );
    assert!(outcome.succeeded);
    assert_eq!(
        fixture.read("posts/table.md"),
        format!("{TABLE_HEAD}{rows}")
    );
}

#[test]
fn a_post_s_pass_that_is_not_measured_counts_for_the_most_kept_alone() {
    let not_measured = PostedSection {
        kind: "not measured",
        bytes_kept: 25_300_000,
        ..measured("typing", "90.000")
    };
    let long_frames = measured("typing", "40.000");

    let outcome = with_three_posts_each_way("layer_scenario_posts_not_measured")
        .file(
            "posts/on-1.json",
            &post("--layers-on panes", "", &[not_measured, long_frames]),
        )
        .layer_scenarios(&["typing", "--posts", "posts"]);

    assert_eq!(
        outcome.output,
        format!(
            "{TABLE_HEAD}| Typing in a note | `--layers-off panes` | 4.40 (40.00, 4.40, 4.10) | 8.50 (9.00, 8.00, 8.50) \
             | 35.90 | within the spread | 200, 0, 0 and 0, 0, 0 | 25.3 and 1.0 |\n\nTable: posts/table.md\n"
        )
    );
}

#[test]
fn a_post_that_does_not_hold_a_scenario_s_whole_run_is_refused() {
    let few_frames = PostedSection {
        frames: 99,
        ..measured("typing", "3.000")
    };
    for (post, why) in [
        (
            post(
                "",
                "\"no caret was placed\"",
                &[measured("typing", "3.000")],
            ),
            "says that something went wrong in its pass: no caret was placed",
        ),
        (
            post("", "", &[measured("strip-pan", "3.000")]),
            "has no section of the scenario typing",
        ),
        (
            post("", "", &[few_frames]),
            "has 99 frames in the scenario typing, fewer than 100",
        ),
        (
            post("", "", &[measured("typing", "null")]),
            "has frames the graphics card never reported finishing in the scenario typing",
        ),
    ] {
        let outcome = with_three_posts_each_way("layer_scenario_posts_refused")
            .file("posts/off-2.json", &post)
            .layer_scenarios(&["typing", "--posts", "posts"]);

        assert_eq!(
            outcome.output,
            format!("cannot measure: posts/off-2.json {why}\n")
        );
        assert!(!outcome.succeeded);
    }
}

#[test]
fn posts_take_no_switch_no_logs_and_no_scenario_the_measuring_build_does_not_run() {
    let fixture = with_three_posts_each_way("layer_scenario_posts_arguments");

    for (arguments, why) in [
        (
            &["--posts", "posts", "--layers-off", "root"][..],
            "--posts reports runs already taken, so it takes no switch\n\nusage: ",
        ),
        (
            &["--posts", "posts", "--logs", "logs"],
            "--posts and --logs each name a folder of runs already taken; give one\n\nusage: ",
        ),
        (
            &["sidebars", "--posts", "posts"],
            "sidebars does not run in the measuring build\n\nusage: ",
        ),
    ] {
        let outcome = fixture.layer_scenarios(arguments);

        assert!(!outcome.succeeded);
        assert!(outcome.output.starts_with(why), "{}", outcome.output);
    }
}
