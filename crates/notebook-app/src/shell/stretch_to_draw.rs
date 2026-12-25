use std::ops::Range;

use geometry::whole_pixels_nearest;
use notebook_view::NotebookView;

use super::NotebookShell;

struct ContentPlace {
    notebook_top_below_content_origin: i64,
}

impl ContentPlace {
    fn below_content_origin(&self, notebook_y: u64) -> f64 {
        let below = self
            .notebook_top_below_content_origin
            .saturating_add_unsigned(notebook_y);
        let far = if below < 0 { i32::MIN } else { i32::MAX };
        f64::from(i32::try_from(below).unwrap_or(far))
    }

    fn in_content(&self, stretch: &Range<u64>) -> Range<f64> {
        self.below_content_origin(stretch.start)..self.below_content_origin(stretch.end)
    }

    fn in_notebook(&self, stretch: &Range<f64>) -> Range<u64> {
        let notebook_y = |below_content_origin: f64| {
            let below = i64::from(whole_pixels_nearest(below_content_origin));
            u64::try_from(below - self.notebook_top_below_content_origin).unwrap_or(0)
        };
        notebook_y(stretch.start)..notebook_y(stretch.end)
    }
}

impl NotebookShell {
    pub(crate) const fn draw_only_what_shows_of_the_notebook_view(&mut self) {
        self.notebook_view_drawing.draws_only_what_shows = true;
    }

    pub(super) fn choose_stretch_to_draw(&mut self) -> Range<u64> {
        let viewport_below_content_origin = self.viewport_below_content_origin();
        let Some(view) = self.view.as_ref() else {
            return 0..0;
        };
        let drawing = &mut self.notebook_view_drawing;
        let laid_out = view
            .laid_out_stretch()
            .filter(|_| !drawing.draws_only_what_shows);
        let Some(laid_out) = laid_out else {
            return view.stretch_of_whole_parts();
        };
        let place = ContentPlace {
            notebook_top_below_content_origin: viewport_below_content_origin
                .saturating_sub_unsigned(view.viewport_offset()),
        };
        let extent = drawing.content.extent_around(
            &place.in_content(&(view.viewport_offset()..view.viewport_bottom())),
            &place.in_content(&(0..view.notebook_height())),
        );
        laid_out_part_with_what_shows(view, &laid_out, &place.in_notebook(&extent))
    }
}

fn laid_out_part_with_what_shows(
    view: &NotebookView,
    laid_out: &Range<u64>,
    extent: &Range<u64>,
) -> Range<u64> {
    let (top, bottom) = (view.viewport_offset(), view.viewport_bottom());
    let part = laid_out.start.max(extent.start)..laid_out.end.min(extent.end);
    if part.start <= top && bottom <= part.end {
        return part;
    }
    let shown = view.stretch_of_whole_parts();
    if part.start < bottom && top < part.end {
        shown.start.min(part.start)..shown.end.max(part.end)
    } else {
        shown
    }
}
