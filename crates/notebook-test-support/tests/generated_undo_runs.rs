use notebook_test_support::GeneratedUndoRun;

const SEEDS: std::ops::Range<u64> = 1..21;

const LENGTH: usize = 40;

#[test]
fn the_fixed_seeds_undo_everything_back_to_the_start_and_redo_everything_to_the_end() {
    for seed in SEEDS {
        let run = GeneratedUndoRun {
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
fn a_failing_run_prints_its_seed_and_the_shortest_steps_that_fail() {
    let run = GeneratedUndoRun {
        seed: 4,
        length: 12,
        last_steps: vec!["on A: expect note count 3".to_owned()],
    };

    let printed = run.run().expect_err("the run fails").to_string();

    let says = "the generated undo run of seed 4 fails, and its shortest failing run keeps 1 entries: on A: expected the notebook to hold 3 notes, but it holds 2\nits steps:\ndevices A B\n";
    assert!(printed.starts_with(says), "{printed}");
    let (_, steps) = printed
        .split_once("sidebars at first launch of the app\n\n")
        .expect("the steps follow the scene");
    let steps: Vec<&str> = (steps.lines())
        .filter(|step| *step != "on A: refresh" && *step != "on B: refresh")
        .collect();
    assert_eq!(
        steps,
        [
            "on A: wait 300 ms",
            "on A: window gains focus",
            "on B: wait 300 ms",
            "on B: window gains focus",
            "on A: repeat 31 times, press keys for move up",
            "on A: repeat 16 times, press keys for extend selection down",
            "on A: press keys for delete backward",
            "on A: press keys for undo",
            "on A: press keys for undo",
            "on A: press keys for redo",
            "on A: press keys for redo",
            "on A: press keys for undo",
            "on A: press keys for undo",
            "on A: press keys for redo",
            "on A: press keys for redo",
            "on A: type \" \"",
            "on A: type \"t1.\"",
            "on A: wait 800 ms",
            "on A: press keys for undo",
            "on A: press keys for undo",
            "on A: press keys for undo",
            "on A: type \" \"",
            "on A: type \"t2.\"",
            "on A: wait 800 ms",
            "on A: launch again",
            "on A: wait 400 ms",
            "on B: wait 400 ms",
            "on A: expect note count 3",
        ]
    );
}
