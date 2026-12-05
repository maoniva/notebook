use std::time::Duration;

use notebook_sync::RoundEnding;
use notebook_sync_net::Backoff;
use sync_protocol::{ErrorReply, RetryAfter, ServerFailure};

fn waits(backoff: &mut Backoff, failure: &ServerFailure, count: usize) -> Vec<u64> {
    (0..count)
        .map(|_| backoff.wait_after(failure).as_secs())
        .collect()
}

#[test]
fn a_server_that_cannot_be_reached_is_tried_after_2_s_doubling_to_60_s() {
    let mut backoff = Backoff::default();
    assert_eq!(
        waits(&mut backoff, &ServerFailure::NoReply, 7),
        vec![2, 4, 8, 16, 32, 60, 60]
    );
}

#[test]
fn a_server_that_fails_is_tried_after_30_s_doubling_to_15_minutes() {
    let mut backoff = Backoff::default();
    assert_eq!(
        waits(
            &mut backoff,
            &ServerFailure::Refused(ErrorReply::Internal),
            7
        ),
        vec![30, 60, 120, 240, 480, 900, 900]
    );
}

#[test]
fn a_server_that_asks_for_a_wait_is_tried_after_that_wait_and_the_doublings_go_on() {
    let mut backoff = Backoff::default();
    let retry = ServerFailure::Refused(ErrorReply::Retry {
        retry_after: RetryAfter::new(7).expect("a wait"),
    });
    let mut seen = waits(&mut backoff, &ServerFailure::NoReply, 2);
    seen.extend(waits(&mut backoff, &retry, 2));
    seen.extend(waits(&mut backoff, &ServerFailure::NoReply, 1));
    assert_eq!(seen, vec![2, 4, 7, 7, 8]);
}

#[test]
fn starting_again_brings_back_the_first_waits() {
    let mut backoff = Backoff::default();
    let _ = waits(&mut backoff, &ServerFailure::NoReply, 4);
    let _ = waits(
        &mut backoff,
        &ServerFailure::BrokeProtocol("odd".to_owned()),
        4,
    );
    backoff.start_again();
    assert_eq!(
        (
            backoff.wait_after(&ServerFailure::NoReply),
            backoff.wait_after(&ServerFailure::BrokeProtocol("odd".to_owned())),
        ),
        (Duration::from_secs(2), Duration::from_secs(30))
    );
}

#[test]
fn rounds_that_each_pull_and_are_then_refused_wait_ever_longer_until_one_ends_without_failure() {
    let mut backoff = Backoff::default();
    let refused = RoundEnding::ServerFailed(ServerFailure::Refused(ErrorReply::QuotaExceeded));
    let seen: Vec<Option<u64>> = [
        &refused,
        &refused,
        &refused,
        &RoundEnding::WithoutFailure,
        &refused,
    ]
    .into_iter()
    .map(|ending| backoff.wait_after_round(ending).map(|wait| wait.as_secs()))
    .collect();
    assert_eq!(seen, vec![Some(30), Some(60), Some(120), None, Some(30)]);
}

#[test]
fn rounds_that_fail_on_the_device_wait_as_refused_ones_do() {
    let mut backoff = Backoff::default();
    let seen: Vec<Option<u64>> = [
        RoundEnding::DeviceFailed,
        RoundEnding::DeviceFailed,
        RoundEnding::WithoutFailure,
        RoundEnding::DeviceFailed,
    ]
    .iter()
    .map(|ending| backoff.wait_after_round(ending).map(|wait| wait.as_secs()))
    .collect();
    assert_eq!(seen, vec![Some(30), Some(60), None, Some(30)]);
}
