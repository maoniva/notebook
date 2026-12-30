use std::rc::Rc;
use std::time::Duration;

use host_contract::{Haptic, PointerKind};

use crate::menu::MENU_VERSIONS;
use crate::picked_version::VersionOnEachPlatform;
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
}

/// What a view's press sends, and when.
#[derive(Clone, Debug)]
pub struct ViewPressParts<A> {
    /// What it sends.
    pub action: Sent<A>,
    /// When it sends `action`.
    pub sends_when: PressSends,
    /// What a finger's press sends in place of `action`, when it is let go over the view, if it differs from a mouse's
    /// or a pen's.
    pub finger_release: Option<Sent<A>>,
}

impl<A> ViewPressParts<A> {
    pub const fn new(sends_when: PressSends, action: Sent<A>) -> Self {
        Self {
            action,
            sends_when,
            finger_release: None,
        }
    }

    /// What a press of a pointer of `kind` sends, and when.
    pub const fn sent_by(&self, kind: PointerKind) -> (&Sent<A>, PressSends) {
        match (&self.finger_release, kind) {
            (Some(finger_release), PointerKind::Finger) => (finger_release, PressSends::OnRelease),
            _ => (&self.action, self.sends_when),
        }
    }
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

/// How long a finger rests on a button that opens a menu before the menu opens under it.
///
/// It counts on a host whose platform shows the menus, and is as long as iOS's own menu buttons wait
/// (`docs/research/ios-native-menus.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FingerRestForMenu {
    /// On a button no scroller moves: 150 ms.
    OnAStillButton,
    /// On a button that scrolls with what is around it, whose finger may be about to scroll: 300 ms.
    OnAScrolledButton,
}

impl FingerRestForMenu {
    /// How long it is.
    #[must_use]
    pub const fn duration(self) -> Duration {
        match self {
            Self::OnAStillButton => Duration::from_millis(150),
            Self::OnAScrolledButton => Duration::from_millis(300),
        }
    }
}

/// The menu a button opens under a finger that rests on it: how long the finger rests, and the menu's version wanted on
/// each platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuUnderAFinger {
    pub rest: FingerRestForMenu,
    pub wanted: VersionOnEachPlatform,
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
/// secondary press on it go, the menu it opens under a finger that rests on it, and whether only a finger's
/// press shows it held.
pub struct PressTaking {
    pub haptic: Option<Haptic>,
    pub enabled_from: Option<Box<dyn Fn() -> bool>>,
    pub finger_presses: FingerPresses,
    pub secondary_presses: SecondaryPresses,
    pub menu_under_a_finger: Option<MenuUnderAFinger>,
    pub shown_held_by_a_finger_only: bool,
}

impl PressTaking {
    pub const PLAIN: Self = Self {
        haptic: None,
        enabled_from: None,
        finger_presses: FingerPresses::UnderTheFinger,
        secondary_presses: SecondaryPresses::Kept,
        menu_under_a_finger: None,
        shown_held_by_a_finger_only: false,
    };
}

impl<A> View<A> {
    /// The view sending `action` when pressed, unless a view over it takes the press first.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(ViewPressParts::new(
            PressSends::OnDown,
            Sent::Action(action),
        ));
        self
    }

    #[must_use]
    pub(crate) fn takes_presses_and_sends_nothing(mut self) -> Self {
        self.press = Some(ViewPressParts::new(
            PressSends::OnDown,
            Sent::ToStore(Rc::new(|_| None)),
        ));
        self
    }

    /// The view sending `action` when a mouse presses it, or when a finger's press on it is let go over it, so that a
    /// pan that starts on it sends nothing.
    #[must_use]
    pub fn on_press_or_finger_release(self, action: A) -> Self
    where
        A: Clone,
    {
        self.on_press_or_finger_release_sent(Sent::Action(action.clone()), Sent::Action(action))
    }

    #[must_use]
    pub(crate) fn on_press_or_finger_release_sent(
        mut self,
        pressed: Sent<A>,
        finger_released: Sent<A>,
    ) -> Self {
        self.press = Some(ViewPressParts {
            finger_release: Some(finger_released),
            ..ViewPressParts::new(PressSends::OnDown, pressed)
        });
        self
    }

    /// The view sending `action` when a press on it is let go over it, unless a view over it takes the press first. It
    /// is held while the press stays over it; a press let go elsewhere, or cancelled, sends nothing.
    #[must_use]
    pub fn on_release(mut self, action: A) -> Self {
        self.press = Some(ViewPressParts::new(
            PressSends::OnRelease,
            Sent::Action(action),
        ));
        self
    }

    /// The view, whose press opens a menu, sending what a finger's lift over it sends already once the finger has
    /// rested on it for as long as `rest` says, where the menu is the platform's, which then follows the finger into the
    /// menu. The lift then sends nothing. Where the kit draws the menus the finger's lift opens them, as
    /// without this.
    #[must_use]
    pub const fn opens_menu_under_a_resting_finger(self, rest: FingerRestForMenu) -> Self {
        self.opens_menu_wanting_under_a_resting_finger(MENU_VERSIONS, rest)
    }

    /// The view [`Self::opens_menu_under_a_resting_finger`] makes, for a button whose menu is a
    /// [`crate::menu_wanting`] of the same versions `wanted`.
    #[must_use]
    pub const fn opens_menu_wanting_under_a_resting_finger(
        mut self,
        wanted: VersionOnEachPlatform,
        rest: FingerRestForMenu,
    ) -> Self {
        self.press_taking.menu_under_a_finger = Some(MenuUnderAFinger { rest, wanted });
        self
    }

    /// The view shown held ([`DrawContext::held`](crate::DrawContext::held)) only under a finger's press, and not under
    /// a mouse's. It is for a view whose mouse press sends its action as it goes down.
    #[must_use]
    pub const fn shown_held_by_a_finger_only(mut self) -> Self {
        self.press_taking.shown_held_by_a_finger_only = true;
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
