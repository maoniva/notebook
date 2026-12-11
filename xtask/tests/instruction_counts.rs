use crate::fixture::{CheckOutcome, Fixture};

const BASELINE_FILE: &str = "crates/notebook-test-support/instruction-counts/baseline.txt";

const BASELINE: &str = "\
# interaction | instructions | why the count is what it is
launch-to-first-frame | 60000000 | the first count
typing-a-key | 1000000 | the first count
";

fn compared(name: &str, baseline: &str, measured: &str) -> CheckOutcome {
    Fixture::new(name)
        .file(BASELINE_FILE, baseline)
        .file("measured.txt", measured)
        .instruction_counts(&["--measured", "measured.txt"])
}

#[test]
fn counts_within_the_allowance_of_their_baselines_pass() {
    let outcome = compared(
        "instruction_counts_within",
        BASELINE,
        "launch-to-first-frame 60500000\ntyping-a-key 990000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60500000 instructions, +0.83% on its baseline of 60000000\n\
         typing-a-key: 990000 instructions, -1.00% on its baseline of 1000000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_count_grown_past_the_allowance_fails_and_names_its_interaction() {
    let outcome = compared(
        "instruction_counts_grown",
        BASELINE,
        "launch-to-first-frame 60000000\ntyping-a-key 1010001\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1010001 instructions, +1.00% on its baseline of 1000000\n\
         \n\
         typing-a-key grew to 1010001 instructions, 1.00% over its baseline of 1000000, past the 1.00% allowed: \
         make it do less, or raise its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
         with the reason it grew\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_count_however_far_under_its_baseline_passes() {
    let outcome = compared(
        "instruction_counts_shrunk",
        BASELINE,
        "launch-to-first-frame 50000000\ntyping-a-key 1000000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 50000000 instructions, -16.67% on its baseline of 60000000\n\
         typing-a-key: 1000000 instructions, +0.00% on its baseline of 1000000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn writing_lowers_a_baseline_its_count_shrank_past_the_allowance_under() {
    let fixture = Fixture::new("instruction_counts_lowered")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "measured.txt",
            "launch-to-first-frame 50000000\ntyping-a-key 995000\n",
        );

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--write",
        "the launch reads one note",
    ]);

    assert_eq!(
        (outcome.succeeded, fixture.read(BASELINE_FILE)),
        (
            true,
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 50000000 | the launch reads one note\n\
             typing-a-key | 1000000 | the first count\n"
                .to_owned()
        )
    );
}

#[test]
fn an_interaction_counted_without_a_baseline_fails() {
    let outcome = compared(
        "instruction_counts_new",
        BASELINE,
        "launch-to-first-frame 60000000\nsearching 48000000\ntyping-a-key 1000000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its baseline of 60000000\n\
         searching: 48000000 instructions, with no baseline\n\
         typing-a-key: 1000000 instructions, +0.00% on its baseline of 1000000\n\
         \n\
         searching has no baseline: add the line \"searching | 48000000 | <why>\" to \
         crates/notebook-test-support/instruction-counts/baseline.txt\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_baseline_of_an_interaction_no_longer_counted_fails() {
    let outcome = compared(
        "instruction_counts_gone",
        BASELINE,
        "typing-a-key 1000000\n",
    );

    assert_eq!(
        outcome.output,
        "typing-a-key: 1000000 instructions, +0.00% on its baseline of 1000000\n\
         \n\
         launch-to-first-frame has a baseline but no count: remove its line from \
         crates/notebook-test-support/instruction-counts/baseline.txt, or bring back its script\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_baseline_without_a_reason_is_refused() {
    let outcome = compared(
        "instruction_counts_no_reason",
        "typing-a-key | 1000000 |\n",
        "typing-a-key 1000000\n",
    );

    assert_eq!(
        outcome.output,
        "crates/notebook-test-support/instruction-counts/baseline.txt:1: expected \
         \"<interaction> | <instructions> | <why>\", with a reason\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn writing_moves_only_the_baselines_past_the_allowance_and_gives_them_the_reason() {
    let fixture = Fixture::new("instruction_counts_written")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "measured.txt",
            "launch-to-first-frame 60100000\nsearching 48000000\ntyping-a-key 1200000\n",
        );

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--write",
        "each key lays out the toolbar",
    ]);

    assert_eq!(
        (outcome.succeeded, fixture.read(BASELINE_FILE)),
        (
            true,
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 60000000 | the first count\n\
             searching | 48000000 | each key lays out the toolbar\n\
             typing-a-key | 1200000 | each key lays out the toolbar\n"
                .to_owned()
        )
    );
}

#[test]
fn the_lines_the_job_prints_are_read_as_measured_counts() {
    let outcome = compared(
        "instruction_counts_printed_lines",
        BASELINE,
        "launch-to-first-frame: 60500000 instructions, +0.83% on its baseline of 60000000\n\
         typing-a-key: 1200000 instructions, +20.00% on its baseline of 1000000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60500000 instructions, +0.83% on its baseline of 60000000\n\
         typing-a-key: 1200000 instructions, +20.00% on its baseline of 1000000\n\
         \n\
         typing-a-key grew to 1200000 instructions, 20.00% over its baseline of 1000000, past the 1.00% allowed: \
         make it do less, or raise its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
         with the reason it grew\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn counting_several_runs_of_a_measured_file_is_refused() {
    let outcome = Fixture::new("instruction_counts_runs_of_measured")
        .file(BASELINE_FILE, BASELINE)
        .file("measured.txt", "typing-a-key 1000000\n")
        .instruction_counts(&["--runs", "5", "--measured", "measured.txt"]);

    assert_eq!(
        outcome.output,
        "--runs counts under Callgrind, so it takes no --measured file\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn writing_some_of_the_counts_keeps_the_baselines_of_the_other_scripts() {
    let fixture = Fixture::new("instruction_counts_written_in_part")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "crates/notebook-test-support/instruction-counts/launch-to-first-frame.script",
            "",
        )
        .file("measured.txt", "typing-a-key 1200000\n");

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--write",
        "each key lays out the toolbar",
    ]);

    assert_eq!(
        (
            outcome.succeeded,
            outcome.output.as_str(),
            fixture.read(BASELINE_FILE).as_str()
        ),
        (
            true,
            "typing-a-key: 1200000 instructions, +0.00% on its baseline of 1200000\n",
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 60000000 | the first count\n\
             typing-a-key | 1200000 | each key lays out the toolbar\n"
        )
    );
}

#[test]
fn comparing_some_of_the_counts_still_fails_for_the_scripts_not_counted() {
    let outcome = Fixture::new("instruction_counts_compared_in_part")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "crates/notebook-test-support/instruction-counts/launch-to-first-frame.script",
            "",
        )
        .file("measured.txt", "typing-a-key 1000000\n")
        .instruction_counts(&["--measured", "measured.txt"]);

    assert_eq!(
        outcome.output,
        "typing-a-key: 1000000 instructions, +0.00% on its baseline of 1000000\n\
         \n\
         launch-to-first-frame has a baseline but no count: remove its line from \
         crates/notebook-test-support/instruction-counts/baseline.txt, or bring back its script\n"
    );
    assert!(!outcome.succeeded);
}
