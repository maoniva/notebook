use geometry::Size;
use host_contract::{Haptics, HostState};
use host_test::{ios_state, linux_desktop_state, macos_desktop_state};

use crate::script::words::Values;

/// The hosts a script can run under, each reporting the abilities and preferences of that platform's host, and iOS's
/// without haptics, as the iOS host reports so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    LinuxDesktop,
    MacosDesktop,
    Ios,
    IosWithoutHaptics,
}

impl HostKind {
    pub const fn state(self, size: Size) -> HostState {
        match self {
            Self::LinuxDesktop => linux_desktop_state(size),
            Self::MacosDesktop => macos_desktop_state(size),
            Self::Ios => ios_state(size),
            Self::IosWithoutHaptics => without_haptics(ios_state(size)),
        }
    }

    pub fn words(self) -> &'static str {
        HOSTS
            .iter()
            .find(|(_, host)| *host == self)
            .map_or("an unnamed host", |(words, _)| words)
    }
}

const HOSTS: &[(&str, HostKind)] = &[
    ("linux desktop", HostKind::LinuxDesktop),
    ("macos desktop", HostKind::MacosDesktop),
    ("ios", HostKind::Ios),
    ("ios without haptics", HostKind::IosWithoutHaptics),
];

const HOST_CHOICES: &str = "linux desktop, macos desktop, ios or ios without haptics";

const fn without_haptics(state: HostState) -> HostState {
    let mut state = state;
    state.abilities.haptics = Haptics::NotPlayed;
    state
}

pub fn read_hosts(values: &mut Values<'_>) -> Result<Vec<HostKind>, String> {
    let mut hosts = vec![values.one_of(HOST_CHOICES, HOSTS)?];
    while values.next_is(",") {
        values.exactly(",")?;
        hosts.push(values.one_of(HOST_CHOICES, HOSTS)?);
    }
    Ok(hosts)
}
