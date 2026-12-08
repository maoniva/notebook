use std::time::Duration;

use rustix::time::{ClockId, clock_gettime};

/// The time the calling thread itself has worked on a processor since it started.
///
/// It is read from the platform's clock of the thread. Time the thread waits, or the system puts it aside for
/// another, does not count.
///
/// # Panics
///
/// Never on a platform whose clock keeps to its contract: a reading before the thread started, or with a second's
/// worth of nanoseconds or more, panics.
#[must_use]
pub fn thread_working_time() -> Duration {
    let worked = clock_gettime(ClockId::ThreadCPUTime);
    Duration::new(
        u64::try_from(worked.tv_sec)
            .expect("a thread's processor clock never reads a time before the thread started"),
        u32::try_from(worked.tv_nsec).expect("a reading's nanoseconds are under one second"),
    )
}

/// Offers the calling thread's working time to the time limit on derived values, as each host does for its interface
/// thread as it starts; a clock a script or test set before stays.
pub fn offer_thread_working_time_to_time_limit() {
    reactive_values::offer_time_limit_clock(thread_working_time);
}
