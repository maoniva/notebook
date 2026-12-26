use crate::fixture::{CheckOutcome, Fixture};
use crate::layer_scenarios::{log_of, run};

fn report_of(name: &str, log: &str) -> CheckOutcome {
    Fixture::new(name)
        .file("logs/strip-pan/strip-pan.log", log)
        .speed(&["strip-pan", "--logs", "logs"])
}

#[test]
fn the_strip_pan_report_holds_the_drawing_of_the_pan_s_own_frames_to_its_budget() {
    let outcome = report_of("speed_strip_pan", &log_of("", &run(4.5, None)));

    assert_eq!(
        outcome.output,
        "The strip's pan: each frame's drawing, the main thread and the graphics card together, in milliseconds\n\
         \n\
         | What | Times | Median | Budget's share within | Slowest |\n\
         |---|---|---|---|---|\n\
         | strip pan frame | 100 | 0.500 | 4.500 | 4.500 |\n\
         \n\
         The strip's pan: 95 in 100 within 4.500 ms, within 95 in 100 within 8 ms\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_strip_pan_over_its_budget_fails_naming_the_budget() {
    let outcome = report_of("speed_strip_pan_over", &log_of("", &run(8.1, None)));

    assert!(outcome.output.ends_with(
        "The strip's pan: 95 in 100 within 8.100 ms, over the budget of 95 in 100 within 8 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_strip_pan_drawn_on_the_software_driver_is_not_reported() {
    let log = log_of("", &run(4.5, None)).replace("software_driver=false", "software_driver=true");

    let outcome = report_of("speed_strip_pan_software_driver", &log);

    assert!(outcome.output.ends_with(
        "/logs/strip-pan/strip-pan.log has frames the software driver drew in place of the graphics card\n"
    ));
    assert!(!outcome.succeeded);
}
