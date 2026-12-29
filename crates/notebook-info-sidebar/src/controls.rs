use drawing::Colour;
use geometry::{Point, Rect, Size};
use interface_kit::{ControlsFade, FootFade, Picture, PictureStep, Theme};

use crate::pressed_switch_label::pressed_switch_label_size;
use crate::theme::HEADER_HEIGHT;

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

const LARGE_AND_SMALL_LETTER: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(2.5, 18.0),
        PictureStep::LineTo(8.0, 5.0),
        PictureStep::LineTo(13.5, 18.0),
        PictureStep::MoveTo(4.6, 13.0),
        PictureStep::LineTo(11.4, 13.0),
        PictureStep::MoveTo(21.0, 10.5),
        PictureStep::LineTo(21.0, 18.0),
        PictureStep::MoveTo(21.0, 12.5),
        PictureStep::LineTo(19.0, 10.5),
        PictureStep::LineTo(17.0, 10.9),
        PictureStep::LineTo(15.7, 13.0),
        PictureStep::LineTo(15.7, 15.5),
        PictureStep::LineTo(17.0, 17.6),
        PictureStep::LineTo(19.0, 18.0),
        PictureStep::LineTo(21.0, 16.0),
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
    /// The switch that gives the start of a sentence its capital, on a host with a checker of spelling.
    Capitals,
    /// The button that opens the settings pane.
    Appearance,
}

impl InfoSidebarControl {
    pub(crate) const SWITCHES: [Self; 2] = [Self::SpellCheck, Self::Capitals];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::SpellCheck => "info sidebar spell check",
            Self::Capitals => "info sidebar capitals",
            Self::Appearance => "info sidebar appearance",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::SpellCheck => "Spell Check",
            Self::Capitals => "Auto-Caps",
            Self::Appearance => "Appearance",
        }
    }

    pub(crate) const fn picture(self) -> Picture {
        match self {
            Self::SpellCheck => LETTER_WITH_A_CHECK_MARK,
            Self::Capitals => LARGE_AND_SMALL_LETTER,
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

/// The words of the label after a press on the capitals switch turned it on or off.
#[must_use]
pub const fn capitals_words(on: bool) -> &'static str {
    if on { "Auto-caps on" } else { "Auto-caps off" }
}

/// Which of the switches among the info sidebar controls are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfoSidebarSwitches {
    /// Whether spelling is checked.
    pub spell_check: bool,
    /// Whether the start of a sentence gets its capital.
    pub capitals: bool,
}

/// How the info sidebar controls show over the sidebar's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfoSidebarControls {
    /// How far up the platform covers the app area at the bottom, as the home indicator does.
    pub covered_bottom: f32,
    /// The paper the label's capsule is filled with.
    pub paper: Colour,
    /// How the note info headers fade into the paper at the sidebar's foot.
    pub foot_fade: FootFade,
    /// The switches, or `None` on a host with no checker of spelling, where none shows.
    pub switches: Option<InfoSidebarSwitches>,
    /// The label of the switch pressed last.
    pub label: Option<PressedSwitchLabel>,
}

impl InfoSidebarControls {
    /// The room below the last note that lets its note info header, which may reach further down than the note, be
    /// scrolled clear of the controls.
    #[must_use]
    pub fn room_below_last_note(&self, theme: &Theme) -> f32 {
        self.above_foot(theme)
            + f32::from(theme.sizes.floating_control.control_size)
            + HEADER_HEIGHT
    }

    pub(crate) fn is_on(&self, control: InfoSidebarControl) -> bool {
        self.switches.is_some_and(|switches| match control {
            InfoSidebarControl::SpellCheck => switches.spell_check,
            InfoSidebarControl::Capitals => switches.capitals,
            InfoSidebarControl::Appearance => false,
        })
    }

    pub(crate) fn place_of(
        &self,
        control: InfoSidebarControl,
        content: Rect,
        theme: &Theme,
    ) -> Rect {
        let sizes = theme.sizes.floating_control;
        let size = f32::from(sizes.control_size);
        let switches: &[InfoSidebarControl] = match self.switches {
            Some(_) => &InfoSidebarControl::SWITCHES,
            None => &[],
        };
        let before = switches
            .iter()
            .take_while(|other| **other != control)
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
        let size = pressed_switch_label_size(self.label.map_or("", |label| label.words), theme);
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
            foot_fade: self.foot_fade,
        }
    }

    fn top(&self, content: Rect, theme: &Theme) -> f32 {
        content.origin.y + content.size.height
            - self.above_foot(theme)
            - f32::from(theme.sizes.floating_control.control_size)
    }

    fn above_foot(&self, theme: &Theme) -> f32 {
        self.covered_bottom + f32::from(theme.sizes.floating_control.foot_room)
    }
}
