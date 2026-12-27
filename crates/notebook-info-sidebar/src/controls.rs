use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use interface_kit::{Picture, PictureStep, Theme, with_kit_fonts};
use text_layout::Paragraph;

use crate::theme::{
    CONTROLS_FADE_ABOVE, PRESSED_SWITCH_LABEL_SIDE_PADDING, PRESSED_SWITCH_LABEL_VERTICAL_PADDING,
};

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
    pub(crate) const FROM_THE_LEADING_SIDE: [Self; 3] =
        [Self::SpellCheck, Self::Capitals, Self::Appearance];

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

/// How one of the switches among the info sidebar controls stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfoSidebarSwitch {
    /// The host can do nothing of what it switches, and it does not show.
    NotOnThisHost,
    /// It is off.
    Off,
    /// It is on.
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
    pub spell_check: InfoSidebarSwitch,
    /// How the capitals switch stands.
    pub capitals: InfoSidebarSwitch,
    /// The label of the switch pressed last.
    pub label: Option<PressedSwitchLabel>,
}

impl InfoSidebarControls {
    const fn switch_of(&self, control: InfoSidebarControl) -> Option<InfoSidebarSwitch> {
        match control {
            InfoSidebarControl::SpellCheck => Some(self.spell_check),
            InfoSidebarControl::Capitals => Some(self.capitals),
            InfoSidebarControl::Appearance => None,
        }
    }

    pub(crate) fn shows(&self, control: InfoSidebarControl) -> bool {
        self.switch_of(control) != Some(InfoSidebarSwitch::NotOnThisHost)
    }

    pub(crate) fn is_on(&self, control: InfoSidebarControl) -> bool {
        self.switch_of(control) == Some(InfoSidebarSwitch::On)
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
        let words = self.label.map_or("", |label| label.words);
        let size = Size::new(
            PRESSED_SWITCH_LABEL_SIDE_PADDING
                .mul_add(2.0, label_layout(words, theme).width().ceil()),
            PRESSED_SWITCH_LABEL_VERTICAL_PADDING
                .mul_add(2.0, f32::from(theme.sizes.words.line_height)),
        );
        Rect::new(
            Point::new(
                content.origin.x + f32::from(sizes.side_room),
                self.top(content, theme) - f32::from(sizes.gap) - size.height,
            ),
            size,
        )
    }

    pub(crate) fn fade(&self, content: Rect, theme: &Theme) -> ControlsFade {
        let top = self.top(content, theme) - CONTROLS_FADE_ABOVE;
        ControlsFade {
            place: Rect::new(
                Point::new(content.origin.x, top),
                Size::new(
                    content.size.width,
                    content.origin.y + content.size.height - top,
                ),
            ),
            depth: CONTROLS_FADE_ABOVE + f32::from(theme.sizes.floating_control.control_size),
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

pub fn label_layout(words: &str, theme: &Theme) -> text_layout::ParagraphLayout {
    with_kit_fonts(|fonts| {
        fonts.lay_out_paragraph(Paragraph::plain(words, theme.sizes.words), u16::MAX)
    })
}

/// The paper the note info headers fade into under the controls: from clear at the top of its place to whole at its
/// depth, the controls' foot, and whole below that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsFade {
    pub(crate) place: Rect,
    depth: f32,
    paper: Colour,
}

impl ControlsFade {
    pub(crate) fn draw(self, display_list: &mut DisplayList) {
        let Size { width, height } = self.place.size;
        display_list.push(DisplayItem::FillRectFadingUp {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(width, self.depth)),
            colour: self.paper,
        });
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(0.0, self.depth),
                Size::new(width, height - self.depth),
            ),
            colour: self.paper,
        });
    }
}
