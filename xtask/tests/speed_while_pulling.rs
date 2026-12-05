use std::fmt::Write as _;

use crate::fixture::Fixture;

fn pulling_log(slowest_key_ms: f64, slowest_save_ms: f64) -> String {
    let mut log = String::new();
    for number in 1..=20 {
        let ms = 0.01f64.mul_add(f64::from(number), 1.0);
        let key = if number >= 19 { slowest_key_ms } else { ms };
        writeln!(log, "key: ms={key:.3}").unwrap();
        writeln!(log, "taking in: ms={:.3} messages=2", ms + 1.0).unwrap();
        let save = if number >= 19 { slowest_save_ms } else { ms };
        writeln!(log, "save: ms={save:.3}").unwrap();
    }
    log.push_str("part work ReadForMerge: ms=1.500 records=16\npulled: notebooks=2 blocks=40150\n");
    log
}

#[test]
fn the_report_of_saving_while_pulling_holds_keys_saves_and_taking_in_to_their_budgets() {
    let outcome = Fixture::new("speed_pulling")
        .file(
            "logs/saving-while-pulling/saving-while-pulling.log",
            &pulling_log(1.2, 2.5),
        )
        .speed(&["saving-while-pulling", "--logs", "logs"]);

    assert!(
        outcome.output.ends_with(
            "| What | Times | Median | Budget's share within | Slowest |\n\
             |---|---|---|---|---|\n\
             | key | 20 | 1.10 | 1.20 | 1.20 |\n\
             | save | 20 | 1.10 | 2.50 | 2.50 |\n\
             | taking in | 20 | 2.10 | 2.19 | 2.20 |\n\
             \n\
             The work for one keystroke while a pull is applied: 95 in 100 within 1.20 ms, within 95 in 100 within 3 ms\n\
             Saving while a pull is applied: 95 in 100 within 2.50 ms, within 95 in 100 within 3 ms, though \
             xtask/src/speed_budgets.rs records it as not held, #271 (docs/not-yet.md, \"Part work within 64 rows in \
             every case\"); once it holds in three runs, take its record of not held out of xtask/src/speed_budgets.rs \
             and say so on #271\n\
             Taking in the sync engine's messages while a pull is applied: 95 in 100 within 2.19 ms, within 95 in 100 \
             within 10 ms\n"
        ),
        "{}",
        outcome.output
    );
    assert!(outcome.output.contains("holding 40150 blocks after"));
    assert!(outcome.succeeded);
}

#[test]
fn a_key_over_its_budget_while_pulling_fails_naming_the_budget() {
    let outcome = Fixture::new("speed_pulling_over")
        .file(
            "logs/saving-while-pulling/saving-while-pulling.log",
            &pulling_log(4.0, 2.5),
        )
        .speed(&["saving-while-pulling", "--logs", "logs"]);

    assert!(outcome.output.contains(
        "The work for one keystroke while a pull is applied: 95 in 100 within 4.00 ms, over the budget of 95 in 100 \
         within 3 ms\n"
    ));
    assert!(!outcome.succeeded);
}

#[test]
fn a_miss_of_a_budget_recorded_as_not_held_is_reported_with_its_issue_and_passes() {
    let outcome = Fixture::new("speed_pulling_not_held")
        .file(
            "logs/saving-while-pulling/saving-while-pulling.log",
            &pulling_log(1.2, 40.0),
        )
        .speed(&["saving-while-pulling", "--logs", "logs"]);

    assert!(
        outcome.output.contains(
            "Saving while a pull is applied: 95 in 100 within 40.00 ms, over the budget of 95 in 100 within 3 ms, \
             not held, #271 (docs/not-yet.md, \"Part work within 64 rows in every case\")\n"
        ),
        "{}",
        outcome.output
    );
    assert!(outcome.succeeded);
}
