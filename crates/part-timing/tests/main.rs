//! Tests of `part-timing` through its public interface, with its build switch off in the workspace's build and on
//! in the run that turns on its feature `on`. Each test runs on a thread of its own, with no part timed.

#[cfg(not(feature = "on"))]
mod switched_off;
#[cfg(feature = "on")]
mod switched_on;
