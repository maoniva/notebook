use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use interface_kit::{FloatingControlSizes, Picture, PictureStep, Theme, with_kit_fonts};
use text_layout::Paragraph;

use crate::theme::{CONTROLS_FADE_ABOVE, LABEL_SIDE_PADDING, LABEL_VERTICAL_PADDING};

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

/// How the info sidebar controls show over the sidebar's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfoSidebarControls {
    /// Their sizes, for the pointer that presses them.
    pub sizes: FloatingControlSizes,
    /// How far up the platform covers the app area at the bottom, as the home indicator does.
    pub covered_bottom: f32,
    /// The paper the note info headers fade into under them.
    pub paper: Colour,
    /// Whether spelling is checked, or nothing on a host with no checker, where the switch does not show.
    pub spell_check: Option<bool>,
    /// The label of the switch pressed last.
    pub label: Option<PressedSwitchLabel>,
}

impl InfoSidebarControls {
    pub(crate) const fn shows(&self, control: InfoSidebarControl) -> bool {
        match control {
            InfoSidebarControl::SpellCheck => self.spell_check.is_some(),
            InfoSidebarControl::Appearance => true,
        }
    }

    pub(crate) fn is_on(&self, control: InfoSidebarControl) -> bool {
        control == InfoSidebarControl::SpellCheck && self.spell_check == Some(true)
    }

    pub(crate) fn place_of(&self, control: InfoSidebarControl, content: Rect) -> Rect {
        let size = f32::from(self.sizes.control_size);
        let before = [
            InfoSidebarControl::SpellCheck,
            InfoSidebarControl::Appearance,
        ]
        .into_iter()
        .take_while(|other| *other != control)
        .filter(|other| self.shows(*other))
        .fold(0.0, |before, _| before + size + f32::from(self.sizes.gap));
        Rect::new(
            Point::new(
                content.origin.x + f32::from(self.sizes.side_room) + before,
                self.top(content),
            ),
            Size::new(size, size),
        )
    }

    pub(crate) fn label_place(&self, content: Rect, theme: &Theme) -> Rect {
        let words = self.label.map_or("", |label| label.words);
        let size = Size::new(
            LABEL_SIDE_PADDING.mul_add(2.0, laid_out(words, theme).width().ceil()),
            LABEL_VERTICAL_PADDING.mul_add(2.0, f32::from(theme.sizes.words.line_height)),
        );
        Rect::new(
            Point::new(
                content.origin.x + f32::from(self.sizes.side_room),
                self.top(content) - f32::from(self.sizes.gap) - size.height,
            ),
            size,
        )
    }

    pub(crate) fn fade(&self, content: Rect) -> ControlsFade {
        let top = self.top(content) - CONTROLS_FADE_ABOVE;
        ControlsFade {
            place: Rect::new(
                Point::new(content.origin.x, top),
                Size::new(
                    content.size.width,
                    content.origin.y + content.size.height - top,
                ),
            ),
            depth: CONTROLS_FADE_ABOVE + f32::from(self.sizes.control_size),
            paper: self.paper,
        }
    }

    fn top(&self, content: Rect) -> f32 {
        content.origin.y + content.size.height
            - self.covered_bottom
            - f32::from(self.sizes.foot_room)
            - f32::from(self.sizes.control_size)
    }
}

pub fn laid_out(words: &str, theme: &Theme) -> text_layout::ParagraphLayout {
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
