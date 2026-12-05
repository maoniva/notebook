use notebook_test_support::GeneratedUndoRun;

const SEEDS: std::ops::Range<u64> = 1..9;

const LENGTH: usize = 30;

#[test]
fn the_fixed_seeds_undo_every_edit_back_to_the_start_and_redo_every_edit_again() {
    for seed in SEEDS {
        let run = GeneratedUndoRun {
            seed,
            length: LENGTH,
        };
        if let Err(failure) = run.run() {
            panic!("{failure}");
        }
    }
}
