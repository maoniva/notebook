use drawing::{DisplayItem, DisplayList};
use geometry::Rect;

use crate::Toolbar;

impl Toolbar {
    /// Where the raised fill of the headings' chosen segment is drawn now, as it slides from one segment to another,
    /// or `None` when no heading is chosen.
    #[must_use]
    pub fn chosen_heading_rect(&self) -> Option<Rect> {
        self.row.segment_choice_rects().first().copied()
    }

    /// Whether nothing of the toolbar moves with time but its row's scrolling: the headings' raised fill is not
    /// sliding.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.row.is_still()
    }

    /// Adds the toolbar to a display list, and its menu over it when it is open, all of it as one picture laid over
    /// what is behind it at `opacity` 255ths, as part way through a fade: from 0 for not drawn to 255 for drawn whole.
    pub fn draw(&self, opacity: u8, display_list: &mut DisplayList) {
        match opacity {
            0 => {}
            u8::MAX => self.draw_whole(display_list),
            _ => {
                let mut items = DisplayList::new();
                self.draw_whole(&mut items);
                display_list.push(DisplayItem::Faded { opacity, items });
            }
        }
    }

    fn draw_whole(&self, display_list: &mut DisplayList) {
        self.row.draw(display_list);
        if let Some(menu) = self.open_menu() {
            menu.draw(display_list);
        }
    }
}
