use geometry::{pixels_from_f64, whole_pixels_at_most};
use host_contract::{HostRequest, ScrollReason, Scrolling};
use notebook_view::NotebookView;

use super::NotebookApp;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KnownScroller {
    extent: u64,
    offset: f64,
    viewport_offset: u64,
}

impl KnownScroller {
    const fn of_view(view: &NotebookView, offset: f64) -> Self {
        Self {
            extent: view.notebook_height(),
            offset,
            viewport_offset: view.viewport_offset(),
        }
    }

    fn moved_with(self, view: &NotebookView) -> Self {
        let viewport_offset_change =
            whole_pixels_as_f64(view.viewport_offset()) - whole_pixels_as_f64(self.viewport_offset);
        Self::of_view(view, self.offset + viewport_offset_change)
    }
}

impl NotebookApp {
    pub(super) fn owns_scroller(&self) -> bool {
        self.host_state
            .is_some_and(|state| state.abilities.scrolling == Scrolling::HostScroller)
    }

    pub(super) fn tell_scroller(&mut self) {
        let Some(view) = self.view.as_ref().filter(|_| self.owns_scroller()) else {
            return;
        };
        let (place, reason) = self.scroller.map_or_else(
            || {
                let offset = whole_pixels_as_f64(view.viewport_offset());
                (KnownScroller::of_view(view, offset), ScrollReason::Jump)
            },
            |known| {
                let reason = if self.revealing {
                    ScrollReason::Reveal
                } else {
                    ScrollReason::KeepAnchor
                };
                (known.moved_with(view), reason)
            },
        );
        self.revealing = false;
        if self.scroller.replace(place) == Some(place) {
            return;
        }
        self.requests.push(HostRequest::SetScroller {
            extent: whole_pixels_as_f64(place.extent),
            offset: place.offset,
            reason,
        });
    }

    pub(super) fn follow_scroller(&mut self, offset: f64) {
        self.bring_view_up_to_date();
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let scrolled_before = view.scrolled_distance();
        let paper_before = view.paper_above_first_note();
        let offset_in_whole_pixels =
            u64::try_from(whole_pixels_at_most(pixels_from_f64(offset))).unwrap_or(0);
        view.scroll_to(offset_in_whole_pixels);
        let paper_put_right = paper_before.saturating_sub(view.paper_above_first_note());
        self.scroller = Some(KnownScroller {
            viewport_offset: view.viewport_offset() + paper_put_right,
            ..KnownScroller::of_view(view, offset)
        });
        if view.scrolled_distance() != scrolled_before {
            self.requests.push(HostRequest::Frame);
        }
    }
}

fn whole_pixels_as_f64(pixels: u64) -> f64 {
    f64::from(u32::try_from(pixels).unwrap_or(u32::MAX))
}
