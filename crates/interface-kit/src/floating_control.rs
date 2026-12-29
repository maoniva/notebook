use drawing::{Colour, DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, Turn};

use crate::bar_drawing::draw_floating_glass;
use crate::{BottomFade, Picture, Theme};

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
        draw_floating_glass(theme, place, display_list);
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
        let picture_place = Rect::new(
            Point::new(inset, inset),
            Size::new(picture_size, picture_size),
        );
        let turn = Turn::new(Point::new(height / 2.0, height / 2.0), self.picture_turned);
        if turn.is_none() {
            self.picture.draw(picture_place, theme.ink, display_list);
        } else {
            let mut picture = DisplayList::new();
            self.picture.draw(picture_place, theme.ink, &mut picture);
            display_list.push(DisplayItem::Group(Group::new(picture).turned(turn)));
        }
    }
}

/// How what scrolls under the controls over a sidebar's foot fades into the paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootFade {
    /// Beside the notebook view: from clear above the controls to whole at their foot in this paper, and whole below
    /// that.
    UnderControls(Colour),
    /// On a phone's strip: over the screen's bottom, below the controls, as the notebook view fades.
    ScreenBottom(BottomFade),
}

/// The paper that what scrolls in a sidebar fades into at its foot, drawn before the controls there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsFade {
    /// Where the content of the sidebar lies.
    pub content: Rect,
    /// Where the controls begin.
    pub controls_top: f32,
    /// How tall the controls are.
    pub controls_height: f32,
    /// How it fades.
    pub foot_fade: FootFade,
}

impl ControlsFade {
    /// Where it lies, beside the content it was made for.
    #[must_use]
    pub fn place(&self) -> Rect {
        let content = self.content;
        match self.foot_fade {
            FootFade::UnderControls(_) => {
                let top = self.controls_top - FloatingControlSizes::FADE_ABOVE;
                Rect::new(
                    Point::new(content.origin.x, top),
                    Size::new(
                        content.size.width,
                        content.origin.y + content.size.height - top,
                    ),
                )
            }
            FootFade::ScreenBottom(fade) => fade.place(content),
        }
    }

    /// Adds it to a display list, from its own top left corner.
    pub fn draw(self, display_list: &mut DisplayList) {
        let size = self.place().size;
        match self.foot_fade {
            FootFade::UnderControls(paper) => {
                let Size { width, height } = size;
                let depth = FloatingControlSizes::FADE_ABOVE + self.controls_height;
                display_list.push(DisplayItem::FillRectFadingUp {
                    rect: Rect::new(Point::new(0.0, 0.0), Size::new(width, depth)),
                    colour: paper,
                });
                display_list.push(DisplayItem::FillRect {
                    rect: Rect::new(Point::new(0.0, depth), Size::new(width, height - depth)),
                    colour: paper,
                });
            }
            FootFade::ScreenBottom(fade) => fade.draw(size, display_list),
        }
    }
}
