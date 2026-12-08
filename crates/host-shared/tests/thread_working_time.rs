use std::time::Duration;

use host_shared::thread_working_time;

#[test]
fn the_thread_s_working_time_moves_while_it_works() {
    let started = thread_working_time();
    while thread_working_time().saturating_sub(started) < Duration::from_millis(5) {
        std::hint::spin_loop();
    }

    assert!(thread_working_time().saturating_sub(started) >= Duration::from_millis(5));
}

#[test]
fn the_thread_s_working_time_leaves_out_a_wait() {
    let started = thread_working_time();

    std::thread::sleep(Duration::from_millis(8));

    assert!(thread_working_time().saturating_sub(started) < Duration::from_millis(8));
}
