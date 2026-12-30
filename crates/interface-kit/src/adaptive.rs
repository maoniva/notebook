use std::fmt;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{HostAbilities, HostState};
use reactive_values::{Reactive, Readable, derived_for_kit};

use crate::picked_version::{Version, VersionOnEachPlatform, picked_version};
use crate::view_tree::{DrawContext, Leaf, View, column, leaf, shown_when_set_up_by};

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
        leaf(
            "version picker",
            VersionPicker {
                wanted,
                host_can_show,
                picked,
            },
        ),
        shown_when_set_up_by(shows(Version::Drawn), drawn),
        shown_when_set_up_by(shows(Version::Platform), view),
    ))
}

struct VersionPicker {
    wanted: VersionOnEachPlatform,
    host_can_show: fn(&HostAbilities) -> bool,
    picked: Reactive<Option<Version>>,
}

impl<A> Leaf<A> for VersionPicker {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        let abilities = &state.abilities;
        let host_can_show = (self.host_can_show)(abilities);
        self.picked
            .set(Some(picked_version(abilities, host_can_show, self.wanted)));
    }
}
