use host_contract::{HostAbilities, HostPlatform};

/// A version of an adaptive component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// The one the kit draws.
    Drawn,
    /// The platform's own.
    Platform,
}

/// The version of an adaptive component the app wants on each platform.
///
/// A component has one as its default, and a use that wants another on one platform changes that one and takes the
/// others from the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionOnEachPlatform {
    /// On an iPhone or an iPad.
    pub ios: Version,
    /// On a Mac.
    pub macos: Version,
    /// On a Linux desktop.
    pub linux: Version,
}

impl VersionOnEachPlatform {
    /// These versions, but for the kit's own on an iPhone or an iPad.
    #[must_use]
    pub const fn with_ours_on_ios(self) -> Self {
        Self {
            ios: Version::Drawn,
            ..self
        }
    }
}

const fn picked_version(
    abilities: &HostAbilities,
    host_can_show: bool,
    wanted: VersionOnEachPlatform,
) -> Version {
    if !host_can_show {
        return Version::Drawn;
    }
    match abilities.host_platform {
        HostPlatform::Ios => wanted.ios,
        HostPlatform::Macos => wanted.macos,
        HostPlatform::Linux => wanted.linux,
    }
}

/// What a component's version is picked by: the version wanted on each platform, and whether a host can show the
/// platform's.
#[derive(Clone, Copy, Debug)]
pub struct VersionChoice {
    /// The version wanted on each platform.
    pub wanted: VersionOnEachPlatform,
    /// Whether a host with these abilities can show the platform's version.
    pub host_can_show: fn(&HostAbilities) -> bool,
}

impl VersionChoice {
    /// The version that shows on a host with these `abilities`: the platform's where the host can show it and it is
    /// wanted on the host's platform, and the drawn one otherwise.
    pub fn picked_on(&self, abilities: &HostAbilities) -> Version {
        picked_version(abilities, (self.host_can_show)(abilities), self.wanted)
    }
}
