use drawing::DisplayList;
use geometry::Rect;
use interface_kit::PlacedRow;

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

    /// The bar as its view draws it: its row, placed at its own origin, and where it floats.
    #[must_use]
    pub fn placed_bar(&self) -> PlacedRow {
        self.row.placed_for_view()
    }

    /// Draws the bar as its view does, onto `display_list`, as a renderer is warmed up with.
    pub fn draw_bar(&self, display_list: &mut DisplayList) {
        if let Some(row) = self.placed_bar().row {
            row.draw(display_list);
        }
    }

    /// The more control's menu as its view draws it, with no row while it is closed.
    #[must_use]
    pub fn placed_menu(&self) -> PlacedRow {
        self.open_menu()
            .map_or_else(PlacedRow::hidden, interface_kit::Row::placed_for_view)
    }
}
