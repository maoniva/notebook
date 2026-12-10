use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use super::places::SidebarSide;
use super::state::PanelsState;

/// A sidebar's panel as it is drawn in its own place, at its whole width: filled, with a hairline along its inner edge.
///
/// It is drawn where the panel's content is laid out, so that it moves with its content and draws nothing again as
/// it slides. It draws whether the panel shows or not: a closed panel's content is laid out outside the area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarPanelDrawing {
    /// The panel's fill.
    pub fill: Colour,
    /// The hairline's colour.
    pub hairline: Colour,
    /// The hairline's width, in pixels.
    pub hairline_width: u16,
    /// The side the panel lies at, whose inner edge holds the hairline.
    pub side: SidebarSide,
}

impl SidebarPanelDrawing {
    /// Draws the panel over `size`, from its top left corner.
    pub fn draw(self, size: Size, display_list: &mut DisplayList) {
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), size),
            colour: self.fill,
        });
        let hairline = f32::from(self.hairline_width);
        let hairline_left = match self.side {
            SidebarSide::Left => size.width - hairline,
            SidebarSide::Right => 0.0,
        };
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(hairline_left, 0.0),
                Size::new(hairline, size.height),
            ),
            colour: self.hairline,
        });
    }
}

impl PanelsState {
    pub(super) const fn panel_drawing(
        &self,
        side: SidebarSide,
        fill: Colour,
    ) -> SidebarPanelDrawing {
        SidebarPanelDrawing {
            fill,
            hairline: self.theme.pane_border,
            hairline_width: self.theme.sizes.sidebar_hairline_width,
            side,
        }
    }
}
