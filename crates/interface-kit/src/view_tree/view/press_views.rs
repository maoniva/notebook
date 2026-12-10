use host_contract::Haptic;

use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

/// Whether a view cuts what the views inside it show to its own rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Clipping {
    /// The views inside it show wherever they lie.
    Free,
    /// They show, are described and are taken only inside its rectangle, which shows them with its corners rounded to
    /// quarter circles of `corner_radius`.
    ToOwnRect {
        /// The radius of its rectangle's corners where it cuts what the views inside it show, 0 for square corners.
        corner_radius: f32,
    },
}

/// When a view's press sends its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressSends {
    /// When the press goes down.
    OnDown,
    /// When the press is let go over the view: a press let go elsewhere, or cancelled, sends nothing.
    OnRelease,
}

/// What a view's press sends, and when.
#[derive(Clone, Debug)]
pub struct ViewPressParts<A> {
    /// What it sends.
    pub action: Sent<A>,
    /// When it sends it.
    pub sends_when: PressSends,
}

/// Which view inside a view a finger's press on it goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FingerPresses {
    /// The view under the finger, as a mouse's press does.
    UnderTheFinger,
    /// The view taking a press whose column the finger is in, where the columns of the views inside, laid side by
    /// side, meet halfway across the gaps between them.
    InTheNearestColumn,
}

/// How a view takes presses: the haptic its press plays, whether it takes one now, and where a finger's press on it
/// goes.
pub struct PressTaking {
    pub haptic: Option<Haptic>,
    pub enabled_from: Option<Box<dyn Fn() -> bool>>,
    pub finger_presses: FingerPresses,
}

impl PressTaking {
    pub const PLAIN: Self = Self {
        haptic: None,
        enabled_from: None,
        finger_presses: FingerPresses::UnderTheFinger,
    };
}

impl<A> View<A> {
    /// The view sending `action` when pressed, unless a view over it takes the press first.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(ViewPressParts {
            action: Sent::Action(action),
            sends_when: PressSends::OnDown,
        });
        self
    }

    /// The view sending `action` when a press on it is let go over it, unless a view over it takes the press first. It
    /// is held while the press stays over it; a press let go elsewhere, or cancelled, sends nothing.
    #[must_use]
    pub fn on_release(mut self, action: A) -> Self {
        self.press = Some(ViewPressParts {
            action: Sent::Action(action),
            sends_when: PressSends::OnRelease,
        });
        self
    }

    /// The view asking the host to play `haptic` when its press sends its action, by the pointer or by Return or
    /// Space while it has the keyboard's focus, on a host that plays haptics.
    #[must_use]
    pub const fn haptic_on_press(mut self, haptic: Haptic) -> Self {
        self.press_taking.haptic = Some(haptic);
        self
    }

    /// The view cutting what the views inside it show, are described at and take to its own rectangle, as a scroll view
    /// does.
    #[must_use]
    pub const fn clips(mut self) -> Self {
        self.clipping = Clipping::ToOwnRect { corner_radius: 0.0 };
        self
    }

    /// The view cutting what the views inside it show to its own rectangle as [`Self::clips`] does, with its corners
    /// rounded to quarter circles of `corner_radius`.
    #[must_use]
    pub const fn clips_rounded(mut self, corner_radius: f32) -> Self {
        self.clipping = Clipping::ToOwnRect { corner_radius };
        self
    }

    /// The view taking its press, from the pointer or a key, only while a property's value is true, and described as
    /// disabled while it is false. A press on it while disabled is taken and sends nothing, and disabling it while a
    /// press that sends on its release holds it lets go of it, sending nothing.
    #[must_use]
    pub fn enabled_from(mut self, enabled: impl Property<bool>) -> Self {
        self.press_taking.enabled_from =
            Some(Box::new(move || enabled.read_with(|enabled| *enabled)));
        self
    }

    /// The view sending a finger's press anywhere on it, its padding and gaps included, to the view inside it whose
    /// column the finger is in, split halfway across each gap between the views that take a press, laid side by side
    /// in order. A press that sends on its release follows the finger by the same columns.
    #[must_use]
    pub(crate) const fn finger_presses_in_columns(mut self) -> Self {
        self.press_taking.finger_presses = FingerPresses::InTheNearestColumn;
        self
    }
}
