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

/// The version that shows on a host with these `abilities`: the platform's where the host can show it and `wanted` asks
/// for it on the host's platform, and the drawn one otherwise.
pub const fn picked_version(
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
