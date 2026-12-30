use std::fmt;

use host_contract::HostAbilities;
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::host_follower::host_follower;
use crate::picked_version::{Version, VersionOnEachPlatform, picked_version};
use crate::view_tree::{PlatformLeaf, View, column, shown_when_set_up_by};

/// The platform's version of an adaptive component.
pub struct PlatformVersion<A> {
    /// Whether a host with these abilities can show it.
    pub host_can_show: fn(&HostAbilities) -> bool,
    /// Sets it up, each time it comes to show.
    pub view: Box<dyn Fn() -> View<A>>,
}

impl<A> fmt::Debug for PlatformVersion<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlatformVersion").finish_non_exhaustive()
    }
}

/// An adaptive component, which shows the platform's version of itself or the kit's own.
///
/// The `platform` version shows where the host can show it and `wanted` asks for it on the host's platform. The one
/// `drawn` sets up shows everywhere else, also where there is no `platform` version at all. Both are made from the same
/// props and send the same actions, so what is around the component cannot tell which shows. The one that shows is
/// picked again when the host's abilities change.
#[must_use]
pub fn adaptive<A: 'static>(
    wanted: VersionOnEachPlatform,
    drawn: impl Fn() -> View<A> + 'static,
    platform: Option<PlatformVersion<A>>,
) -> View<A> {
    let Some(PlatformVersion {
        host_can_show,
        view,
    }) = platform
    else {
        return drawn();
    };
    let picked = Reactive::new_for_kit("picked version", None);
    let shows = move |version: Version| {
        derived_for_kit("version shows", move || picked.get() == Some(version))
    };
    column((
        host_follower("version picker", move |state| {
            let abilities = &state.abilities;
            picked.set(Some(picked_version(
                abilities,
                host_can_show(abilities),
                wanted,
            )));
        }),
        shown_when_set_up_by(shows(Version::Drawn), drawn),
        shown_when_set_up_by(shows(Version::Platform), view),
    ))
}

/// An adaptive component that is an overlay of one leaf, for [`View::overlay`], as a menu is.
///
/// `platform` shows in place of `drawn` where the host can show it and it is wanted on the host's platform. Its version
/// is picked as the overlay opens, and stays until it closes.
pub fn adaptive_overlay<A>(drawn: View<A>, platform: PlatformLeaf<A>) -> View<A> {
    drawn.or_leaf_of_the_platform(platform)
}
