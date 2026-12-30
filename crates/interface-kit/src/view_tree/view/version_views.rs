use std::rc::Rc;

use host_contract::{HostAbilities, HostState};

use crate::picked_version::{Version, VersionOnEachPlatform, picked_version};
use crate::view_tree::leaf::Leaf;
use crate::view_tree::view::View;

/// The platform version of an overlay of one leaf.
pub struct PlatformLeaf<A> {
    /// The version wanted on each platform.
    pub wanted: VersionOnEachPlatform,
    /// Whether a host with these abilities can show it.
    pub host_can_show: fn(&HostAbilities) -> bool,
    /// The leaf that shows it, in place of the drawn version's.
    pub leaf: Rc<dyn Leaf<A>>,
}

impl<A> View<A> {
    pub(crate) fn or_leaf_of_the_platform(mut self, platform: PlatformLeaf<A>) -> Self {
        self.platform_leaf = Some(platform);
        self
    }

    pub(crate) fn with_version_picked(mut self, state: Option<&HostState>) -> Self {
        let platform = self.platform_leaf.take().zip(state);
        if let Some((platform, HostState { abilities, .. })) = platform {
            let host_can_show = (platform.host_can_show)(abilities);
            if picked_version(abilities, host_can_show, platform.wanted) == Version::Platform {
                self.leaf = Some(platform.leaf);
            }
        }
        self
    }
}
