use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use interface_kit::Theme;
use text_layout::TextColours;

use crate::theme::{
    PRESSED_SWITCH_LABEL_FILL_PERCENT, PRESSED_SWITCH_LABEL_INK_PERCENT,
    PRESSED_SWITCH_LABEL_PADDING,
};
use crate::views::{lay_out, share_of};

/// The label of the switch pressed last, as its view draws it from its top left corner.
///
/// Its words lie on a capsule of the paper, a little see-through, that is drawn only where a header lies under it: laid
/// over bare paper it would show nothing but how the renderer rounds it.
#[derive(Clone, Debug, PartialEq)]
pub struct PressedSwitchLabelDrawing {
    pub words: &'static str,
    pub paper: Colour,
    /// Where it lies, in the sidebar's coordinates.
    pub place: Rect,
    /// The parts of its place that headers lie under, in the sidebar's coordinates.
    pub over_headers: Vec<Rect>,
    pub theme: Theme,
}

impl PressedSwitchLabelDrawing {
    pub fn draw(&self, display_list: &mut DisplayList) {
        let size = self.place.size;
        for part in &self.over_headers {
            let mut capsule = DisplayList::new();
            capsule.push(DisplayItem::FillRoundedRect {
                rect: Rect::new(Point::new(0.0, 0.0), size),
                corner_radius: size.height / 2.0,
                colour: share_of(self.paper, PRESSED_SWITCH_LABEL_FILL_PERCENT),
            });
            display_list.push(DisplayItem::Clip {
                rect: Rect::new(
                    Point::new(
                        part.origin.x - self.place.origin.x,
                        part.origin.y - self.place.origin.y,
                    ),
                    part.size,
                ),
                corner_radius: 0.0,
                items: capsule,
            });
        }
        let padding = PRESSED_SWITCH_LABEL_PADDING;
        lay_out(self.words, self.theme.sizes.words).draw(
            Point::new(padding.width, padding.height),
            TextColours {
                ink: share_of(self.theme.ink, PRESSED_SWITCH_LABEL_INK_PERCENT),
                highlight: self.theme.label_highlight,
            },
            display_list,
        );
    }
}

/// How much room the label takes with `words` in it.
pub fn pressed_switch_label_size(words: &str, theme: &Theme) -> Size {
    let padding = PRESSED_SWITCH_LABEL_PADDING;
    let style = theme.sizes.words;
    Size::new(
        padding
            .width
            .mul_add(2.0, lay_out(words, style).width().ceil()),
        padding.height.mul_add(2.0, f32::from(style.line_height)),
    )
}
