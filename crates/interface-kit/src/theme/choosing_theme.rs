use host_contract::{Appearance, HostState, PointerKind};

use super::ControlSizes;
use super::bar_motions::{FINGER_BAR_MOTION, MOUSE_BAR_MOTION};
use crate::Theme;

impl Theme {
    /// The theme of `appearance`: [`Self::LIGHT`] or [`Self::DARK`].
    #[must_use]
    pub const fn for_appearance(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::LIGHT,
            Appearance::Dark => Self::DARK,
        }
    }

    /// The theme of the host's appearance mode in `state`, sized for its primary pointer.
    #[must_use]
    pub const fn for_host(state: &HostState) -> Self {
        Self::for_appearance(state.preferences.appearance)
            .for_pointer(state.abilities.primary_pointer)
    }

    /// This theme for `pointer`: sized for it, with the motion of a bar of controls on its platform.
    #[must_use]
    pub const fn for_pointer(self, pointer: PointerKind) -> Self {
        Self {
            sizes: ControlSizes::for_pointer(pointer),
            bar_motion: match pointer {
                PointerKind::Finger => FINGER_BAR_MOTION,
                PointerKind::Mouse | PointerKind::Pen => MOUSE_BAR_MOTION,
            },
            ..self
        }
    }
}
