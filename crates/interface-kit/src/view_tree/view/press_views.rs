use host_contract::{Haptic, PointerKind};

use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::View;

/// Whether a view cuts what the views inside it show to its own rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clipping {
    /// The views inside it show wherever they lie.
    Free,
    /// They show, are described and are taken only inside its rectangle.
    ToOwnRect,
    /// They are described and taken as inside its rectangle, and show with its corners rounded to quarter circles of
    /// half its height.
    ToOwnCapsule,
}

/// When a view's press sends its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressSends {
    /// When the press goes down.
    OnDown,
    /// When the press is let go over the view: a press let go elsewhere, or cancelled, sends nothing.
    OnRelease,
    /// When a mouse's press goes down, and when a finger's is let go over the view, so that a pan of a scroll view
    /// around it that starts on the view sends nothing.
    ByPointerKind,
}

impl PressSends {
    /// Whether a press of a pointer of `kind` sends when it is let go, rather than as it goes down.
    pub const fn on_release_of(self, kind: PointerKind) -> bool {
        match self {
            Self::OnDown => false,
            Self::OnRelease => true,
            Self::ByPointerKind => matches!(kind, PointerKind::Finger),
        }
    }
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
    /// The nearest to the finger of the views inside that take a press, laid side by side, splitting each gap between
    /// them halfway.
    NearestTheFinger,
}

/// Whether a secondary press on a view goes to what lies under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondaryPresses {
    /// It stays the view's.
    Kept,
    /// It goes to what lies under the view and the views inside it.
    PassedOn,
}

/// How a view takes presses: the haptic its press plays, whether it takes one now, and where a finger's press and a
/// secondary press on it go.
pub struct PressTaking {
    pub haptic: Option<Haptic>,
    pub enabled_from: Option<Box<dyn Fn() -> bool>>,
    pub finger_presses: FingerPresses,
    pub secondary_presses: SecondaryPresses,
}

impl PressTaking {
    pub const PLAIN: Self = Self {
        haptic: None,
        enabled_from: None,
        finger_presses: FingerPresses::UnderTheFinger,
        secondary_presses: SecondaryPresses::Kept,
    };
}

impl<A> View<A> {
    /// The view sending `action` when pressed, unless a view over it takes the press first.
    #[must_use]
    pub fn on_press(self, action: A) -> Self {
        self.on_press_sent(Sent::Action(action))
    }

    #[must_use]
    pub(crate) fn on_press_sent(self, sent: Sent<A>) -> Self {
        self.sending_when(PressSends::OnDown, sent)
    }

    #[must_use]
    pub(crate) fn on_press_or_a_fingers_release_sent(self, sent: Sent<A>) -> Self {
        self.sending_when(PressSends::ByPointerKind, sent)
    }

    fn sending_when(mut self, sends_when: PressSends, action: Sent<A>) -> Self {
        self.press = Some(ViewPressParts { action, sends_when });
        self
    }

    /// The view sending `action` when a press on it is let go over it, unless a view over it takes the press first. It
    /// is held while the press stays over it; a press let go elsewhere, or cancelled, sends nothing.
    #[must_use]
    pub fn on_release(self, action: A) -> Self {
        self.sending_when(PressSends::OnRelease, Sent::Action(action))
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
        self.clipping = Clipping::ToOwnRect;
        self
    }

    /// The view cutting what the views inside it show to its own rectangle as [`Self::clips`] does, rounded
    /// to quarter circles of half its height.
    #[must_use]
    pub const fn clips_to_capsule(mut self) -> Self {
        self.clipping = Clipping::ToOwnCapsule;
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

    /// A secondary press on the view or a view inside it goes to what lies under it, such as one on a button that
    /// floats over a page whose right click acts on the page. A primary press stays the view's.
    #[must_use]
    pub const fn passes_secondary_presses(mut self) -> Self {
        self.press_taking.secondary_presses = SecondaryPresses::PassedOn;
        self
    }

    #[must_use]
    pub(crate) const fn finger_presses_the_nearest_view(mut self) -> Self {
        self.press_taking.finger_presses = FingerPresses::NearestTheFinger;
        self
    }
}
