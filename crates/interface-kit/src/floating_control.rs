use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::{Paragraph, ParagraphLayout, TextColours};

use crate::bar_drawing::draw_glass;
use crate::{Picture, Theme, with_kit_fonts};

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
    /// Where the content of the sidebar lies.
    pub content: Rect,
    /// Where the controls begin.
    pub controls_top: f32,
    /// How tall the controls are.
    pub controls_height: f32,
    /// The colour it fades into.
    pub paper: Colour,
}

impl ControlsFade {
    /// Where it lies, beside the content it was made for.
    #[must_use]
    pub fn place(&self) -> Rect {
        let content = self.content;
        let top = self.controls_top - FloatingControlSizes::FADE_ABOVE;
        Rect::new(
            Point::new(content.origin.x, top),
            Size::new(
                content.size.width,
                content.origin.y + content.size.height - top,
            ),
        )
    }

    /// Adds it to a display list, from its own top left corner.
    pub fn draw(self, display_list: &mut DisplayList) {
        let Size { width, height } = self.place().size;
        let depth = FloatingControlSizes::FADE_ABOVE + self.controls_height;
        display_list.push(DisplayItem::FillRectFadingUp {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(width, depth)),
            colour: self.paper,
        });
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, depth), Size::new(width, height - depth)),
            colour: self.paper,
        });
    }
}

/// How much room a label of `words` that floats over a sidebar's foot takes in `theme`.
#[must_use]
pub fn floating_label_size(words: &str, theme: &Theme) -> Size {
    let padding = FloatingControlSizes::LABEL_PADDING;
    Size::new(
        padding
            .width
            .mul_add(2.0, label_layout(words, theme).width().ceil()),
        padding
            .height
            .mul_add(2.0, f32::from(theme.sizes.words.line_height)),
    )
}

/// A label of words that floats over a sidebar's foot, as its view draws it from its top left corner: a capsule of its
/// fill, with no edge or shadow of its own, and the words in their ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatingLabelDrawing<'words> {
    /// Its words.
    pub words: &'words str,
    /// What fills its capsule.
    pub fill: Colour,
    /// The colour of its words.
    pub ink: Colour,
}

impl FloatingLabelDrawing<'_> {
    /// Adds it to a display list, as large as [`floating_label_size`] says of its words.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        let size = floating_label_size(self.words, theme);
        display_list.push(DisplayItem::FillRoundedRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            corner_radius: size.height / 2.0,
            colour: self.fill,
        });
        let padding = FloatingControlSizes::LABEL_PADDING;
        label_layout(self.words, theme).draw(
            Point::new(padding.width, padding.height),
            TextColours {
                ink: self.ink,
                highlight: theme.label_highlight,
            },
            display_list,
        );
    }
}

fn label_layout(words: &str, theme: &Theme) -> ParagraphLayout {
    with_kit_fonts(|fonts| {
        fonts.lay_out_paragraph(Paragraph::plain(words, theme.sizes.words), u16::MAX)
    })
}
