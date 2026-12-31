use host_contract::HostAbilities;

use crate::picked_version::{Version, VersionChoice, VersionOnEachPlatform};

/// The version of a paste control wanted on each platform, where its use does not say otherwise.
///
/// It is the platform's on an iPhone or an iPad, which pastes without asking the person first, and the app's own
/// elsewhere.
pub const PASTE_CONTROL_VERSIONS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

/// The version of a paste control that shows on a host with these `abilities`, where its use wants the versions
/// `wanted`.
///
/// Where it is the platform's, the use lays it over a view that draws no word of its own
/// ([`crate::View::platform_paste_control_over`]).
#[must_use]
pub fn paste_control_version_on(
    wanted: VersionOnEachPlatform,
    abilities: &HostAbilities,
) -> Version {
    VersionChoice {
        wanted,
        host_can_show: |abilities| abilities.paste_control.is_the_platforms(),
    }
    .picked_on(abilities)
}
