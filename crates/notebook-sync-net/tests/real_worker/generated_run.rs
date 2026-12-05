use notebook_test_support::GeneratedRun;

use super::contract::worker_over_network;

#[test]
fn a_generated_run_of_two_devices_ends_with_every_library_alike_through_the_worker() {
    let run = GeneratedRun {
        seed: 3,
        length: 40,
        last_steps: Vec::new(),
    };

    if let Err(failure) = run.run_once_on(Box::new(worker_over_network())) {
        panic!("{failure}");
    }
}
