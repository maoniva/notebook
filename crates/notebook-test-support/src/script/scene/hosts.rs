use geometry::Size;
use host_contract::{
    Alerts, DayPickers, Haptics, HeldRows, HostAbilities, HostState, Menus, Scrolling, Secrets,
    SpellChecker, TextLookUp,
};
use host_test::{ios_state, linux_desktop_state, macos_desktop_state};

use crate::script::words::Values;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HostPlatform {
    LinuxDesktop,
    MacosDesktop,
    MacosDesktopSigned,
    Ios,
    IosWithoutHaptics,
    IosLeavingScrollingToTheApp,
}

impl HostPlatform {
    fn state(self, size: Size) -> HostState {
        match self {
            Self::LinuxDesktop => linux_desktop_state(size),
            Self::MacosDesktop => macos_desktop_state(size),
            Self::MacosDesktopSigned => with_shared_secrets(macos_desktop_state(size)),
            Self::Ios => ios_state(size),
            Self::IosWithoutHaptics => without_haptics(ios_state(size)),
            Self::IosLeavingScrollingToTheApp => leaving_scrolling_to_the_app(ios_state(size)),
        }
    }

    const fn menus_of_its_own(self) -> Menus {
        match self {
            Self::LinuxDesktop | Self::MacosDesktop | Self::MacosDesktopSigned => Menus::Platform,
            Self::Ios | Self::IosWithoutHaptics | Self::IosLeavingScrollingToTheApp => {
                Menus::PlatformWithButtonRows
            }
        }
    }

    const fn held_rows_showing(self, menus: Menus) -> HeldRows {
        match self {
            Self::Ios | Self::IosWithoutHaptics | Self::IosLeavingScrollingToTheApp
                if menus.are_the_platforms() =>
            {
                HeldRows::LiftedByPlatform
            }
            _ => HeldRows::TimedByApp,
        }
    }

    fn words(self) -> &'static str {
        HOSTS
            .iter()
            .find(|(_, host)| *host == self)
            .map_or("an unnamed host", |(words, _)| words)
    }
}

/// A host a script runs under: a platform's, with the checker of spelling its line gives it, and showing the
/// platform's menus, or its menus and alerts, or those and its day picker, and looking text up where its line says so.
///
/// Each platform reports the abilities and preferences of its host, and iOS's without haptics, as the iOS host reports
/// so far, and leaving scrolling to the app, as a platform with a touch screen and no scrollers of its own would.
/// macOS's keeps no secrets, so it syncs nothing, unless it is signed for the keychain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostKind {
    platform: HostPlatform,
    spell_checker: SpellChecker,
    shown_by_platform: ShownByPlatform,
    text_look_up: TextLookUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShownByPlatform {
    Nothing,
    Menus,
    MenusAndAlerts,
    MenusAlertsAndDayPicker,
}

impl HostKind {
    pub fn state(self, size: Size) -> HostState {
        let mut state = self.platform.state(size);
        state.abilities.spell_checker = self.spell_checker;
        let menus_of_its_own = self.platform.menus_of_its_own();
        let (menus, alerts, day_pickers) = match self.shown_by_platform {
            ShownByPlatform::Nothing => (Menus::Drawn, Alerts::Drawn, DayPickers::Drawn),
            ShownByPlatform::Menus => (menus_of_its_own, Alerts::Drawn, DayPickers::Drawn),
            ShownByPlatform::MenusAndAlerts => {
                (menus_of_its_own, Alerts::Platform, DayPickers::Drawn)
            }
            ShownByPlatform::MenusAlertsAndDayPicker => {
                (menus_of_its_own, Alerts::Platform, DayPickers::Platform)
            }
        };
        state.abilities.menus = menus;
        state.abilities.alerts = alerts;
        state.abilities.day_pickers = day_pickers;
        state.abilities.held_rows = self.platform.held_rows_showing(menus);
        state.abilities.text_look_up = self.text_look_up;
        state
    }

    pub fn words(self) -> String {
        let spell_checker = SPELL_CHECKERS
            .iter()
            .find(|(_, checker)| *checker == self.spell_checker)
            .map(|(words, _)| *words);
        let shown_by_platform = SHOWN_BY_PLATFORM
            .iter()
            .find(|(_, shown)| *shown == self.shown_by_platform)
            .map(|(words, _)| *words);
        let look_up = (self.text_look_up == TextLookUp::Panel).then_some(LOOKING_TEXT_UP);
        [
            Some(self.platform.words()),
            spell_checker,
            shown_by_platform,
            look_up,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
    }
}

const SHOWN_BY_PLATFORM: &[(&str, ShownByPlatform)] = &[
    ("showing the platform's menus", ShownByPlatform::Menus),
    (
        "showing the platform's menus and alerts",
        ShownByPlatform::MenusAndAlerts,
    ),
    (
        "showing the platform's menus and alerts and day picker",
        ShownByPlatform::MenusAlertsAndDayPicker,
    ),
];

const LOOKING_TEXT_UP: &str = "looking text up";

const SPELL_CHECKERS: &[(&str, SpellChecker)] = &[
    ("with a spell checker", SpellChecker::FindsAndReplaces),
    (
        "that finds misspelled words",
        SpellChecker::FindsAndSuggests,
    ),
];

const HOSTS: &[(&str, HostPlatform)] = &[
    ("linux desktop", HostPlatform::LinuxDesktop),
    ("macos desktop", HostPlatform::MacosDesktop),
    (
        "macos desktop signed for the keychain",
        HostPlatform::MacosDesktopSigned,
    ),
    ("ios", HostPlatform::Ios),
    ("ios without haptics", HostPlatform::IosWithoutHaptics),
    (
        "ios leaving scrolling to the app",
        HostPlatform::IosLeavingScrollingToTheApp,
    ),
];

/// Whether a scene can name a host with `abilities`, whatever checker of spelling it is given and whoever shows its
/// menus and dialogs and lifts its held rows, and whether it looks text up.
pub fn scripts_name_a_host_with(abilities: HostAbilities) -> bool {
    HOSTS.iter().any(|(_, platform)| {
        let named = platform.state(Size::new(0.0, 0.0)).abilities;
        abilities
            == HostAbilities {
                spell_checker: abilities.spell_checker,
                menus: abilities.menus,
                held_rows: abilities.held_rows,
                alerts: abilities.alerts,
                day_pickers: abilities.day_pickers,
                text_look_up: abilities.text_look_up,
                ..named
            }
    })
}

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
    let platform = values.one_of(HOST_CHOICES, HOSTS)?;
    let spell_checker = if values.next_is("with") || values.next_is("that") {
        values.one_of(
            "\"with a spell checker\" or \"that finds misspelled words\"",
            SPELL_CHECKERS,
        )?
    } else {
        SpellChecker::None
    };
    let shown_by_platform = if values.next_is("showing") {
        values.one_of(
            "\"showing the platform's menus\", \"showing the platform's menus and alerts\" or \"showing the platform's menus and alerts and day picker\"",
            SHOWN_BY_PLATFORM,
        )?
    } else {
        ShownByPlatform::Nothing
    };
    let text_look_up = if values.next_is("looking") {
        values.one_of(LOOKING_TEXT_UP, &[(LOOKING_TEXT_UP, TextLookUp::Panel)])?
    } else {
        TextLookUp::None
    };
    Ok(HostKind {
        platform,
        spell_checker,
        shown_by_platform,
        text_look_up,
    })
}

pub fn read_hosts(values: &mut Values<'_>) -> Result<Vec<HostKind>, String> {
    let mut hosts = vec![read_host(values)?];
    while values.next_is(",") {
        values.exactly(",")?;
        hosts.push(read_host(values)?);
    }
    Ok(hosts)
}
