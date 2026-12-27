use notebook_test_support::{GeneratedRun, shortest_failing};

const SEEDS: std::ops::Range<u64> = 1..9;

const LENGTH: usize = 40;

#[test]
fn the_fixed_seeds_end_with_every_library_alike_and_nothing_lost() {
    for seed in SEEDS {
        let run = GeneratedRun {
            seed,
            length: LENGTH,
            last_steps: Vec::new(),
        };
        if let Err(failure) = run.run() {
            panic!("{failure}");
        }
    }
}

#[test]
fn a_failing_run_prints_its_seed_and_shrinks_to_the_shortest_schedule() {
    let run = GeneratedRun {
        seed: 3,
        length: 12,
        last_steps: vec![
            "expect every library holds text \"never typed\" in a live note".to_owned(),
        ],
    };

    let failure = run.run().expect_err("the run fails");

    assert_eq!(failure.seed, 3);
    assert_eq!(failure.entries, 0);
    assert_eq!(
        failure.message,
        "line 24: on A: no live note holds the text \"never typed\""
    );
    assert_eq!(
        failure.script,
        "devices A B
notebook \"Journal\"
note
  body \"Groceries\"
note
  body \"Plan the launch\"
  body \"Book the hall\"
host linux desktop with a spell checker
app area 1200 by 800
launched at 2026-11-19 09:00:00
sidebars at first launch of the app

on A: refresh
on A: wait 7 ms
on B: refresh
on B: wait 14 ms
on A: wait 800 ms
on B: wait 800 ms
sync all
expect every device syncs twice with nothing new
expect every library holds the same rows
expect every live note holds a block
expect unique order keys and notebook names
expect every library holds text \"never typed\" in a live note
"
    );
}

#[test]
fn shrinking_keeps_only_the_entries_the_failure_needs() {
    let entries: Vec<u32> = (1..=20).collect();

    let shortest = shortest_failing(&entries, |kept| kept.contains(&4) && kept.contains(&17));

    assert_eq!(shortest, vec![4, 17]);
}

const SEED_THAT_IGNORES_A_WORD: u64 = 4;
const SEED_THAT_IGNORES_WORDS_ON_TWO_DEVICES: u64 = 6;

#[test]
fn a_word_ignored_in_a_run_is_looked_for_in_every_library_at_its_end() {
    let run = GeneratedRun {
        seed: SEED_THAT_IGNORES_A_WORD,
        length: LENGTH,
        last_steps: vec![
            "expect every library holds text \"never typed\" in a live note".to_owned(),
        ],
    };

    let failure = run.run_unshrunk().expect_err("the run fails");

    let lines: Vec<&str> = failure.script.lines().collect();
    assert!(lines.contains(&"on A: click menu item \"Ignore Spelling\""));
    assert!(lines.contains(&"expect every library ignores \"teh\""));
}

#[test]
fn a_run_ignores_words_on_two_devices_and_every_library_ends_with_both() {
    let run = GeneratedRun {
        seed: SEED_THAT_IGNORES_WORDS_ON_TWO_DEVICES,
        length: LENGTH,
        last_steps: vec![
            "expect every library holds text \"never typed\" in a live note".to_owned(),
        ],
    };

    let failure = run.run_unshrunk().expect_err("the run fails");

    assert!(failure.message.contains("never typed"));
    let lines: Vec<&str> = failure.script.lines().collect();
    assert!(lines.contains(&"on C: click menu item \"Ignore Spelling\""));
    assert!(lines.contains(&"on D: click menu item \"Ignore Spelling\""));
    assert!(lines.contains(&"expect every library ignores \"teh\""));
    assert!(lines.contains(&"expect every library ignores \"Teh\""));
}
