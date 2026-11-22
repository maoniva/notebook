use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Scaling};
use interface_kit::BarLook;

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

    /// Adds the toolbar to a display list, and its menu over it when it is open, all of it as one picture drawn as
    /// `look` says part way through its coming or going: at its opacity, from 0 for not drawn to 255 for drawn whole,
    /// and at its scale about `grows_from`.
    pub fn draw(&self, look: BarLook, grows_from: Point, display_list: &mut DisplayList) {
        let opacity = look.opacity;
        let scaling = Scaling::new(grows_from, look.scale);
        if opacity == 0 {
            return;
        }
        if opacity == u8::MAX && scaling.is_none() {
            self.draw_whole(display_list);
            return;
        }
        let mut items = DisplayList::new();
        self.draw_whole(&mut items);
        if scaling.is_none() {
            display_list.push(DisplayItem::Faded { opacity, items });
            return;
        }
        let scaled = DisplayItem::Scaled { scaling, items };
        if opacity == u8::MAX {
            display_list.push(scaled);
            return;
        }
        let mut items = DisplayList::new();
        items.push(scaled);
        display_list.push(DisplayItem::Faded { opacity, items });
    }

    /// The glass of the bar and of its open menu drawn whole, at its whole size, without their controls, and the
    /// rectangle outside which it draws nothing: what of the toolbar lies over what is behind it everywhere it
    /// reaches, its shadows included.
    #[must_use]
    pub fn glass(&self) -> (Rect, DisplayList) {
        let mut glass = DisplayList::new();
        self.row.draw_glass(&mut glass);
        let mut reach = self.row.reach();
        if let Some(menu) = self.open_menu() {
            menu.draw_glass(&mut glass);
            reach = reach.spanning(menu.reach());
        }
        (reach, glass)
    }

    fn draw_whole(&self, display_list: &mut DisplayList) {
        self.row.draw(display_list);
        if let Some(menu) = self.open_menu() {
            menu.draw(display_list);
        }
    }
}
