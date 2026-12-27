use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{Paragraph, ParagraphLayout, TextColours};

use crate::bar_drawing::draw_glass;
use crate::{Picture, Theme, with_kit_fonts};

/// How far above the controls over a sidebar's foot what scrolls under them begins to fade out into the paper.
pub const CONTROLS_FADE_ABOVE: f32 = 24.0;

const LABEL_SIDE_PADDING: f32 = 12.0;

const LABEL_VERTICAL_PADDING: f32 = 6.0;

/// The sizes of the round controls that float over a sidebar's foot, in pixels, for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FloatingControlSizes {
    /// How wide and tall a control is.
    pub control_size: u16,
    /// How wide and tall the picture in its middle is.
    pub picture_size: u16,
    /// The room between two controls side by side, and between them and what shows above them.
    pub gap: u16,
    /// The room between the sidebar's side and the first control.
    pub side_room: u16,
    /// The room between the controls and the sidebar's foot, or what the platform covers of it.
    pub foot_room: u16,
}

/// A control that floats over what is under it, as its view draws it from its top left corner.
///
/// It is round where it is as wide as it is tall, and otherwise a capsule with its picture in the round part at its
/// leading end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingControlDrawing {
    /// How wide and tall it is.
    pub size: Size,
    /// Its picture, drawn in the middle of its leading end.
    pub picture: Picture,
    /// How far its picture is turned about its middle, in degrees clockwise.
    pub picture_turned: f32,
    /// Whether it is filled, as a switch is while it is on.
    pub on: bool,
    /// Whether a press holds it.
    pub held: bool,
}

impl FloatingControlDrawing {
    /// Adds it to a display list: its shadow, fill and hairline, the fill of its state, and its picture in the theme's
    /// ink.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        let height = self.size.height;
        let place = Rect::new(Point::new(0.0, 0.0), self.size);
        draw_glass(theme, place, display_list);
        let state_fill = if self.held {
            Some(theme.held_fill)
        } else if self.on {
            Some(theme.on_fill)
        } else {
            None
        };
        if let Some(colour) = state_fill {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: place,
                corner_radius: height / 2.0,
                colour,
            });
        }
        let picture_size = f32::from(theme.sizes.floating_control.picture_size);
        let inset = (height - picture_size) / 2.0;
        self.picture.draw_turned(
            Rect::new(
                Point::new(inset, inset),
                Size::new(picture_size, picture_size),
            ),
            self.picture_turned,
            theme.ink,
            display_list,
        );
    }
}

/// The paper that what scrolls under the controls over a sidebar's foot fades into: from clear at the top of its place
/// to whole at the controls' foot, and whole below that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsFade {
    place: Rect,
    depth: f32,
    paper: Colour,
}

impl ControlsFade {
    /// The fade into `paper` under controls from `controls_top`, as tall as `controls_height`, over the foot of a
    /// sidebar whose content lies at `content`.
    #[must_use]
    pub fn under_controls(
        content: Rect,
        controls_top: f32,
        controls_height: f32,
        paper: Colour,
    ) -> Self {
        let top = controls_top - CONTROLS_FADE_ABOVE;
        Self {
            place: Rect::new(
                Point::new(content.origin.x, top),
                Size::new(
                    content.size.width,
                    content.origin.y + content.size.height - top,
                ),
            ),
            depth: CONTROLS_FADE_ABOVE + controls_height,
            paper,
        }
    }

    /// Where it lies, beside the content it was made for.
    #[must_use]
    pub const fn place(&self) -> Rect {
        self.place
    }

    /// Adds it to a display list, from its own top left corner.
    pub fn draw(self, display_list: &mut DisplayList) {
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

/// How much room a label of `words` that floats over a sidebar's foot takes in `theme`.
#[must_use]
pub fn floating_label_size(words: &str, theme: &Theme) -> Size {
    Size::new(
        LABEL_SIDE_PADDING.mul_add(2.0, label_layout(words, theme).width().ceil()),
        LABEL_VERTICAL_PADDING.mul_add(2.0, f32::from(theme.sizes.words.line_height)),
    )
}

/// Adds a label of `words` that floats over a sidebar's foot to a display list, from its own top left corner: the
/// controls' shadow, fill and hairline, and the words in the theme's ink.
pub fn draw_floating_label(words: &str, theme: &Theme, display_list: &mut DisplayList) {
    draw_glass(
        theme,
        Rect::new(Point::new(0.0, 0.0), floating_label_size(words, theme)),
        display_list,
    );
    label_layout(words, theme).draw(
        Point::new(LABEL_SIDE_PADDING, LABEL_VERTICAL_PADDING),
        TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        },
        display_list,
    );
}

fn label_layout(words: &str, theme: &Theme) -> ParagraphLayout {
    with_kit_fonts(|fonts| {
        fonts.lay_out_paragraph(Paragraph::plain(words, theme.sizes.words), u16::MAX)
    })
}
