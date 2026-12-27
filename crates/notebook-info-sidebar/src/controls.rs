use drawing::Colour;
use geometry::{Point, Rect, Size};
use interface_kit::{ControlsFade, Picture, PictureStep, Theme, floating_label_size};

const LETTER_WITH_A_CHECK_MARK: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(3.0, 15.0),
        PictureStep::LineTo(7.5, 4.0),
        PictureStep::LineTo(12.0, 15.0),
        PictureStep::MoveTo(4.6, 11.0),
        PictureStep::LineTo(10.4, 11.0),
        PictureStep::MoveTo(11.5, 17.5),
        PictureStep::LineTo(14.5, 20.5),
        PictureStep::LineTo(21.0, 12.5),
    ],
};

const TWO_SLIDERS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(4.0, 8.0),
        PictureStep::LineTo(20.0, 8.0),
        PictureStep::MoveTo(15.0, 5.0),
        PictureStep::LineTo(15.0, 11.0),
        PictureStep::MoveTo(4.0, 16.0),
        PictureStep::LineTo(20.0, 16.0),
        PictureStep::MoveTo(9.0, 13.0),
        PictureStep::LineTo(9.0, 19.0),
    ],
};

/// One of the round buttons over the info sidebar's foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoSidebarControl {
    /// The switch that checks spelling, on a host with a checker of spelling.
    SpellCheck,
    /// The button that opens the settings pane.
    Appearance,
}

impl InfoSidebarControl {
    pub(crate) const FROM_THE_LEADING_SIDE: [Self; 2] = [Self::SpellCheck, Self::Appearance];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::SpellCheck => "info sidebar spell check",
            Self::Appearance => "info sidebar appearance",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::SpellCheck => "Spell Check",
            Self::Appearance => "Appearance",
        }
    }

    pub(crate) const fn picture(self) -> Picture {
        match self {
            Self::SpellCheck => LETTER_WITH_A_CHECK_MARK,
            Self::Appearance => TWO_SLIDERS,
        }
    }
}

/// What the label above the info sidebar controls says of the switch pressed last, and whether it still shows or fades
/// out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressedSwitchLabel {
    /// Its words, such as "Spell check on".
    pub words: &'static str,
    /// Whether it shows, rather than fading out or gone.
    pub shown: bool,
}

/// The words of the label after a press on the spell check switch turned it on or off.
#[must_use]
pub const fn spell_check_words(on: bool) -> &'static str {
    if on {
        "Spell check on"
    } else {
        "Spell check off"
    }
}

/// How the spell check switch stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellCheckSwitch {
    /// The host has no checker of spelling, and the switch does not show.
    NoChecker,
    /// Spelling is not checked.
    Off,
    /// Spelling is checked.
    On,
}

/// How the info sidebar controls show over the sidebar's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfoSidebarControls {
    /// How far up the platform covers the app area at the bottom, as the home indicator does.
    pub covered_bottom: f32,
    /// The paper the note info headers fade into under them.
    pub paper: Colour,
    /// How the spell check switch stands.
    pub spell_check: SpellCheckSwitch,
    /// The label of the switch pressed last.
    pub label: Option<PressedSwitchLabel>,
}

impl InfoSidebarControls {
    pub(crate) const fn shows(&self, control: InfoSidebarControl) -> bool {
        match control {
            InfoSidebarControl::SpellCheck => {
                !matches!(self.spell_check, SpellCheckSwitch::NoChecker)
            }
            InfoSidebarControl::Appearance => true,
        }
    }

    pub(crate) fn is_on(&self, control: InfoSidebarControl) -> bool {
        control == InfoSidebarControl::SpellCheck && self.spell_check == SpellCheckSwitch::On
    }

    pub(crate) fn place_of(
        &self,
        control: InfoSidebarControl,
        content: Rect,
        theme: &Theme,
    ) -> Rect {
        let sizes = theme.sizes.floating_control;
        let size = f32::from(sizes.control_size);
        let before = InfoSidebarControl::FROM_THE_LEADING_SIDE
            .into_iter()
            .take_while(|other| *other != control)
            .filter(|other| self.shows(*other))
            .fold(0.0, |before, _| before + size + f32::from(sizes.gap));
        Rect::new(
            Point::new(
                content.origin.x + f32::from(sizes.side_room) + before,
                self.top(content, theme),
            ),
            Size::new(size, size),
        )
    }

    pub(crate) fn label_place(&self, content: Rect, theme: &Theme) -> Rect {
        let sizes = theme.sizes.floating_control;
        let size = floating_label_size(self.label.map_or("", |label| label.words), theme);
        Rect::new(
            Point::new(
                content.origin.x + f32::from(sizes.side_room),
                self.top(content, theme) - f32::from(sizes.gap) - size.height,
            ),
            size,
        )
    }

    pub(crate) fn fade(&self, content: Rect, theme: &Theme) -> ControlsFade {
        let sizes = theme.sizes.floating_control;
        ControlsFade {
            content,
            controls_top: self.top(content, theme),
            controls_height: f32::from(sizes.control_size),
            above: f32::from(sizes.fade_above),
            paper: self.paper,
        }
    }

    fn top(&self, content: Rect, theme: &Theme) -> f32 {
        let sizes = theme.sizes.floating_control;
        content.origin.y + content.size.height
            - self.covered_bottom
            - f32::from(sizes.foot_room)
            - f32::from(sizes.control_size)
    }
}
