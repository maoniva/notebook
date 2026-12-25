use std::fmt;
use std::time::Duration;

use host_contract::{Haptic, Haptics, HostRequest, HostState, ServiceRequest};

use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// A haptic the app asked the host to play, with the host's time when it asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayedHaptic {
    pub haptic: Haptic,
    pub at: Duration,
}

impl fmt::Display for PlayedHaptic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = HAPTICS
            .iter()
            .find(|(_, haptic)| *haptic == self.haptic)
            .map_or("an unnamed haptic", |(words, _)| words);
        write!(f, "{words} at {} ms", self.at.as_millis())
    }
}

/// The steps about haptics, read beside the others.
pub const HAPTIC_STEPS: &[(&str, ReadStep)] = &[("expect haptics", read_expect_haptics)];

const HAPTICS: &[(&str, Haptic)] = &[
    ("armed", Haptic::Armed),
    ("disarmed", Haptic::Disarmed),
    ("lifted", Haptic::Lifted),
    ("place changed", Haptic::PlaceChanged),
    ("caught", Haptic::Caught),
];

fn read_expect_haptics(values: &mut Values) -> Result<Step, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Expect(Expectation::Haptics(Vec::new())));
    }
    let mut haptics = Vec::new();
    for haptic_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut haptic_values = Values::new(haptic_words);
        let haptic =
            haptic_values.one_of("armed, disarmed, lifted, place changed or caught", HAPTICS)?;
        haptic_values.exactly("at")?;
        let millis = haptic_values.number("a whole number of milliseconds")?;
        haptic_values.exactly("ms")?;
        haptic_values.end()?;
        haptics.push(PlayedHaptic {
            haptic,
            at: Duration::from_millis(millis),
        });
    }
    Ok(Step::Expect(Expectation::Haptics(haptics)))
}

/// The haptics the app asked for that no expectation has checked yet, and the host's time, which moves only when
/// the script waits.
#[derive(Debug, Default)]
pub struct ScriptHaptics {
    time: Duration,
    asked: Vec<PlayedHaptic>,
}

impl ScriptHaptics {
    /// Moves the time on by `duration`, as the script's wait does.
    pub fn wait(&mut self, duration: Duration) {
        self.time += duration;
    }

    /// Keeps the haptics among `requests`, at the time now.
    pub fn take_requests(&mut self, requests: &[HostRequest]) {
        for request in requests {
            if let HostRequest::Service {
                service: ServiceRequest::PlayHaptic(haptic),
                ..
            } = request
            {
                self.asked.push(PlayedHaptic {
                    haptic: *haptic,
                    at: self.time,
                });
            }
        }
    }

    /// Checks that the haptics asked for since the last check are `expected`, or none at all when `state` says the
    /// host plays no haptics, since such a host gets no request.
    pub fn check(&mut self, expected: &[PlayedHaptic], state: &HostState) -> Result<(), String> {
        let plays_haptics = state.abilities.haptics == Haptics::Played;
        let asked = std::mem::take(&mut self.asked);
        let expected = if plays_haptics { expected } else { &[] };
        if asked == expected {
            return Ok(());
        }
        let said = |haptics: &[PlayedHaptic]| {
            if haptics.is_empty() {
                "none".to_owned()
            } else {
                haptics
                    .iter()
                    .map(PlayedHaptic::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        let host = if plays_haptics {
            ""
        } else {
            " from a host that plays none"
        };
        Err(format!(
            "expected the haptics {}{host}, but the app asked for {}",
            said(expected),
            said(&asked)
        ))
    }
}
