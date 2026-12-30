use super::MENU_VERSIONS;
use super::menu_view::menu_version_choice;
use crate::picked_version::VersionOnEachPlatform;
use crate::view_tree::{FingerRestForMenu, MenuUnderAFinger, View};

impl<A> View<A> {
    /// The view, whose press opens a menu, sending what a finger's lift over it sends already once the finger has
    /// rested on it for as long as `rest` says, where the menu is the platform's, which then follows the finger into the
    /// menu. The lift then sends nothing. Where the kit draws the menu the finger's lift opens it, as without this.
    #[must_use]
    pub fn opens_menu_under_a_resting_finger(self, rest: FingerRestForMenu) -> Self {
        self.opens_menu_wanting_under_a_resting_finger(MENU_VERSIONS, rest)
    }

    /// The view [`Self::opens_menu_under_a_resting_finger`] makes, for a button whose menu is a
    /// [`crate::menu_wanting`] of the same versions `wanted`.
    #[must_use]
    pub fn opens_menu_wanting_under_a_resting_finger(
        mut self,
        wanted: VersionOnEachPlatform,
        rest: FingerRestForMenu,
    ) -> Self {
        self.press_taking.menu_under_a_finger = Some(MenuUnderAFinger {
            rest,
            choice: menu_version_choice(wanted),
        });
        self
    }
}
