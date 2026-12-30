use std::rc::Rc;

use host_contract::HostState;

use crate::picked_version::{Version, VersionChoice};
use crate::view_tree::leaf::Leaf;
use crate::view_tree::view::View;

/// The platform version of an overlay of one leaf.
pub struct PlatformLeaf<A> {
    /// What says whether it shows.
    pub choice: VersionChoice,
    /// The leaf that shows it, in place of the drawn version's.
    pub leaf: Rc<dyn Leaf<A>>,
}

impl<A> View<A> {
    pub(crate) fn or_leaf_of_the_platform(mut self, platform: PlatformLeaf<A>) -> Self {
        self.platform_leaf = Some(platform);
        self
    }

    pub(crate) fn with_version_picked(mut self, state: Option<&HostState>) -> Self {
        let Some(state) = state else {
            return self;
        };
        if let Some(platform) = self.platform_leaf.take()
            && platform.choice.picked_on(&state.abilities) == Version::Platform
        {
            self.leaf = Some(platform.leaf);
        }
        self
    }
}
