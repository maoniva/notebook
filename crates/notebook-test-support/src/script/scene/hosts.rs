use geometry::Size;
use host_contract::{Haptics, HostState, Scrolling, Secrets};
use host_test::{ios_state, linux_desktop_state, macos_desktop_state};

use crate::script::words::Values;

/// The hosts a script can run under, each reporting the abilities and preferences of that platform's host, and iOS's
/// without haptics, as the iOS host reports so far, and leaving scrolling to the app, as a platform with a touch screen
/// and no scrollers of its own would. macOS's keeps no secrets, so it syncs nothing, unless it is signed for the
/// keychain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKind {
    LinuxDesktop,
    MacosDesktop,
    MacosDesktopSigned,
    Ios,
    IosWithoutHaptics,
    IosLeavingScrollingToTheApp,
}

impl HostKind {
    pub fn state(self, size: Size) -> HostState {
        match self {
            Self::LinuxDesktop => linux_desktop_state(size),
            Self::MacosDesktop => macos_desktop_state(size),
            Self::MacosDesktopSigned => with_shared_secrets(macos_desktop_state(size)),
            Self::Ios => ios_state(size),
            Self::IosWithoutHaptics => without_haptics(ios_state(size)),
            Self::IosLeavingScrollingToTheApp => leaving_scrolling_to_the_app(ios_state(size)),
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
    (
        "macos desktop signed for the keychain",
        HostKind::MacosDesktopSigned,
    ),
    ("ios", HostKind::Ios),
    ("ios without haptics", HostKind::IosWithoutHaptics),
    (
        "ios leaving scrolling to the app",
        HostKind::IosLeavingScrollingToTheApp,
    ),
];

const HOST_CHOICES: &str = "linux desktop, macos desktop, macos desktop signed for the keychain, ios, ios without haptics or ios leaving scrolling to the app";

const fn with_shared_secrets(state: HostState) -> HostState {
    let mut state = state;
    state.abilities.secrets = Secrets::Shared;
    state
}

const fn without_haptics(state: HostState) -> HostState {
    let mut state = state;
    state.abilities.haptics = Haptics::NotPlayed;
    state
}

const fn leaving_scrolling_to_the_app(state: HostState) -> HostState {
    let mut state = state;
    state.abilities.scrolling = Scrolling::AppMomentum;
    state
}

pub fn read_host(values: &mut Values<'_>) -> Result<HostKind, String> {
    values.one_of(HOST_CHOICES, HOSTS)
}

pub fn read_hosts(values: &mut Values<'_>) -> Result<Vec<HostKind>, String> {
    let mut hosts = vec![read_host(values)?];
    while values.next_is(",") {
        values.exactly(",")?;
        hosts.push(read_host(values)?);
    }
    Ok(hosts)
}
