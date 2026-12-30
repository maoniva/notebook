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

fn compared_against_base(name: &str, baseline: &str, base: &str, measured: &str) -> CheckOutcome {
    compared_against_base_with_its_baselines(name, BASELINE, baseline, base, measured)
}

fn compared_against_base_with_its_baselines(
    name: &str,
    base_baseline: &str,
    baseline: &str,
    base: &str,
    measured: &str,
) -> CheckOutcome {
    Fixture::new(name)
        .file(BASELINE_FILE, baseline)
        .file("base.txt", base)
        .file("base-baseline.txt", base_baseline)
        .file("measured.txt", measured)
        .instruction_counts(&[
            "--measured",
            "measured.txt",
            "--against",
            "base.txt",
            "--base-baseline",
            "base-baseline.txt",
        ])
}

#[test]
fn a_count_within_the_allowance_of_its_bases_count_passes_however_far_past_its_baseline() {
    let outcome = compared_against_base(
        "instruction_counts_against_within",
        BASELINE,
        "launch-to-first-frame 61000000\ntyping-a-key 1020000\n",
        "launch-to-first-frame 61000000\ntyping-a-key 1025000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 61000000 instructions, +0.00% on its base's 61000000, +1.67% on its baseline of 60000000\n\
         typing-a-key: 1025000 instructions, +0.49% on its base's 1020000, +2.50% on its baseline of 1000000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_count_grown_past_the_allowance_of_a_change_on_its_bases_count_fails_and_names_both() {
    let outcome = compared_against_base(
        "instruction_counts_against_grown",
        BASELINE,
        "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1005001\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1005001 instructions, +0.50% on its base's 1000000, +0.50% on its baseline of 1000000\n\
         \n\
         typing-a-key grew to 1005001 instructions, 0.50% over its base's 1000000, past the 0.50% a change may add: \
         make it do less, or set its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
         to the count, with the reason it grew\n"
    );
    assert!(!outcome.succeeded);
}

fn compared_after_a_merge(name: &str, measured: &str) -> CheckOutcome {
    Fixture::new(name)
        .file(BASELINE_FILE, BASELINE)
        .file(
            "base.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 900000\n",
        )
        .file("measured.txt", measured)
        .instruction_counts(&[
            "--measured",
            "measured.txt",
            "--against",
            "base.txt",
            "--after-merge",
        ])
}

#[test]
fn a_count_grown_past_the_allowance_of_a_change_but_within_that_of_a_merge_passes_after_a_merge() {
    let outcome = compared_after_a_merge(
        "instruction_counts_after_a_merge_within",
        "launch-to-first-frame 60000000\ntyping-a-key 909000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 909000 instructions, +1.00% on its base's 900000, -9.10% on its baseline of 1000000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_count_grown_past_the_allowance_of_a_merge_fails_after_a_merge_though_it_is_under_its_baseline()
{
    let outcome = compared_after_a_merge(
        "instruction_counts_after_a_merge_grown",
        "launch-to-first-frame 60000000\ntyping-a-key 909001\n",
    );

    assert!(
        outcome.output.ends_with(
            "typing-a-key grew to 909001 instructions, 1.00% over its base's 900000, past the 1.00% a merge may add: \
             make it do less, or set its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
             to the count, with the reason it grew\n"
        ),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn the_allowance_after_a_merge_is_refused_without_the_counts_of_a_base() {
    let outcome = Fixture::new("instruction_counts_after_a_merge_without_a_base")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "measured.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        )
        .instruction_counts(&["--measured", "measured.txt", "--after-merge"]);

    assert_eq!(
        outcome.output,
        "--after-merge says how far a count may grow past its base's, so it needs --against\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_baseline_raised_above_the_bases_count_lets_a_change_grow_up_to_it() {
    let outcome = compared_against_base(
        "instruction_counts_against_raised",
        "launch-to-first-frame | 60000000 | the first count\n\
         typing-a-key | 1030000 | each key lays out the toolbar\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1030000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1030000 instructions, +3.00% on its base's 1000000, +0.00% on its baseline of 1030000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_baseline_raised_less_than_the_growth_does_not_let_it_pass() {
    let outcome = compared_against_base(
        "instruction_counts_against_raised_too_little",
        "launch-to-first-frame | 60000000 | the first count\n\
         typing-a-key | 1010000 | each key lays out the toolbar\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1030000\n",
    );

    assert!(
        outcome.output.ends_with(
            "typing-a-key grew to 1030000 instructions, 3.00% over its base's 1000000, past the 0.50% a change may add: \
             make it do less, or set its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
             to the count, with the reason it grew\n"
        ),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn an_interaction_the_base_did_not_count_is_held_to_its_baseline() {
    let outcome = compared_against_base(
        "instruction_counts_against_new_script",
        BASELINE,
        "launch-to-first-frame 60000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1020000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1020000 instructions, +2.00% on its baseline of 1000000\n\
         \n\
         typing-a-key grew to 1020000 instructions, 2.00% over its baseline of 1000000, past the 1.00% allowed: \
         make it do less, or raise its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
         with the reason it grew\n"
    );
    assert!(!outcome.succeeded);
}

#[test]
fn comparing_against_the_base_still_needs_a_baseline_for_each_count() {
    let outcome = compared_against_base(
        "instruction_counts_against_no_baseline",
        BASELINE,
        "launch-to-first-frame 60000000\nsearching 48000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\nsearching 48000000\ntyping-a-key 1000000\n",
    );

    assert!(
        outcome.output.ends_with(
            "searching has no baseline: add the line \"searching | 48000000 | <why>\" to \
             crates/notebook-test-support/instruction-counts/baseline.txt\n"
        ),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn saved_counts_are_read_back_as_a_base_and_as_measured_counts() {
    let fixture = Fixture::new("instruction_counts_saved")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "measured.txt",
            "launch-to-first-frame: 60500000 instructions, +0.83% on its baseline of 60000000\n\
             typing-a-key 1000000\n",
        );

    let saved = fixture.instruction_counts(&["--measured", "measured.txt", "--save", "saved.txt"]);
    let against =
        fixture.instruction_counts(&["--measured", "saved.txt", "--against", "saved.txt"]);

    assert_eq!(
        (
            saved.succeeded,
            fixture.read("saved.txt"),
            against.succeeded
        ),
        (
            true,
            "launch-to-first-frame 60500000\ntyping-a-key 1000000\n".to_owned(),
            true
        )
    );
}

#[test]
fn counts_are_saved_even_when_they_fail() {
    let fixture = Fixture::new("instruction_counts_saved_failing")
        .file(BASELINE_FILE, BASELINE)
        .file(
            "measured.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1200000\n",
        );

    let outcome =
        fixture.instruction_counts(&["--measured", "measured.txt", "--save", "saved.txt"]);

    assert_eq!(
        (outcome.succeeded, fixture.read("saved.txt")),
        (
            false,
            "launch-to-first-frame 60000000\ntyping-a-key 1200000\n".to_owned()
        )
    );
}

#[test]
fn writing_against_the_base_sets_the_baseline_of_a_count_past_the_allowance_of_a_change() {
    let fixture = Fixture::new("instruction_counts_written_against_base")
        .file(BASELINE_FILE, BASELINE)
        .file("base-baseline.txt", BASELINE)
        .file(
            "base.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        )
        .file(
            "measured.txt",
            "launch-to-first-frame 60100000\ntyping-a-key 1007000\n",
        );

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--against",
        "base.txt",
        "--base-baseline",
        "base-baseline.txt",
        "--write",
        "each key compares one more setting",
    ]);

    assert_eq!(
        (outcome.succeeded, fixture.read(BASELINE_FILE)),
        (
            true,
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 60000000 | the first count\n\
             typing-a-key | 1007000 | each key compares one more setting\n"
                .to_owned()
        )
    );
}

#[test]
fn a_baseline_left_above_the_bases_count_by_an_earlier_shrink_does_not_let_a_change_grow() {
    let outcome = compared_against_base(
        "instruction_counts_against_old_headroom",
        BASELINE,
        "launch-to-first-frame 60000000\ntyping-a-key 970000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1009000\n",
    );

    assert!(
        outcome.output.ends_with(
            "typing-a-key grew to 1009000 instructions, 4.02% over its base's 970000, past the 0.50% a change may add: \
             make it do less, or set its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
             to the count, with the reason it grew\n"
        ),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn without_the_bases_baselines_a_raised_baseline_lets_no_growth_through() {
    let outcome = Fixture::new("instruction_counts_against_no_base_baselines")
        .file(
            BASELINE_FILE,
            "launch-to-first-frame | 60000000 | the first count\n\
             typing-a-key | 1030000 | each key lays out the toolbar\n",
        )
        .file(
            "base.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        )
        .file(
            "measured.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1030000\n",
        )
        .instruction_counts(&["--measured", "measured.txt", "--against", "base.txt"]);

    assert!(
        outcome.output.ends_with(
            "typing-a-key grew to 1030000 instructions, 3.00% over its base's 1000000, past the 0.50% a change may add: \
             make it do less, or set its baseline in crates/notebook-test-support/instruction-counts/baseline.txt \
             to the count, with the reason it grew\n"
        ),
        "{}",
        outcome.output
    );
    assert!(!outcome.succeeded);
}

#[test]
fn a_count_past_its_raised_baseline_but_within_the_allowance_of_it_passes() {
    let outcome = compared_against_base(
        "instruction_counts_against_past_raised",
        "launch-to-first-frame | 60000000 | the first count\n\
         typing-a-key | 1020000 | each key lays out the toolbar\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1030000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1030000 instructions, +3.00% on its base's 1000000, +0.98% on its baseline of 1020000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_baseline_the_base_did_not_have_lets_a_change_grow_to_it() {
    let outcome = compared_against_base_with_its_baselines(
        "instruction_counts_against_new_baseline",
        "launch-to-first-frame | 60000000 | the first count\n",
        "launch-to-first-frame | 60000000 | the first count\n\
         typing-a-key | 1030000 | each key lays out the toolbar\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 1030000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 1030000 instructions, +3.00% on its base's 1000000, +0.00% on its baseline of 1030000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn a_baseline_set_to_the_count_below_the_one_an_earlier_shrink_left_lets_the_change_grow() {
    let outcome = compared_against_base(
        "instruction_counts_against_set_below_old_headroom",
        "launch-to-first-frame | 60000000 | the first count\n\
         typing-a-key | 980000 | each key lays out the toolbar\n",
        "launch-to-first-frame 60000000\ntyping-a-key 970000\n",
        "launch-to-first-frame 60000000\ntyping-a-key 980000\n",
    );

    assert_eq!(
        outcome.output,
        "launch-to-first-frame: 60000000 instructions, +0.00% on its base's 60000000, +0.00% on its baseline of 60000000\n\
         typing-a-key: 980000 instructions, +1.03% on its base's 970000, +0.00% on its baseline of 980000\n"
    );
    assert!(outcome.succeeded);
}

#[test]
fn writing_against_the_base_after_an_earlier_shrink_sets_a_baseline_that_passes() {
    let fixture = Fixture::new("instruction_counts_written_against_old_headroom")
        .file(BASELINE_FILE, BASELINE)
        .file("base-baseline.txt", BASELINE)
        .file(
            "base.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 970000\n",
        )
        .file(
            "measured.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 980000\n",
        );

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--against",
        "base.txt",
        "--base-baseline",
        "base-baseline.txt",
        "--write",
        "each key lays out the toolbar",
    ]);

    assert_eq!(
        (outcome.succeeded, fixture.read(BASELINE_FILE)),
        (
            true,
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 60000000 | the first count\n\
             typing-a-key | 980000 | each key lays out the toolbar\n"
                .to_owned()
        )
    );
}

#[test]
fn writing_against_the_base_a_count_back_at_the_bases_baseline_sets_a_reason_that_passes() {
    let fixture = Fixture::new("instruction_counts_written_back_to_the_bases_baseline")
        .file(BASELINE_FILE, BASELINE)
        .file("base-baseline.txt", BASELINE)
        .file(
            "base.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 990000\n",
        )
        .file(
            "measured.txt",
            "launch-to-first-frame 60000000\ntyping-a-key 1000000\n",
        );

    let outcome = fixture.instruction_counts(&[
        "--measured",
        "measured.txt",
        "--against",
        "base.txt",
        "--base-baseline",
        "base-baseline.txt",
        "--write",
        "each key lays out the toolbar again",
    ]);

    assert_eq!(
        (outcome.succeeded, fixture.read(BASELINE_FILE)),
        (
            true,
            "# interaction | instructions | why the count is what it is\n\
             launch-to-first-frame | 60000000 | the first count\n\
             typing-a-key | 1000000 | each key lays out the toolbar again\n"
                .to_owned()
        )
    );
}
