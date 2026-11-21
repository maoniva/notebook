use host_contract::{App, EventOutcome, Scroller, ScrollerMotion, ScrollerName};

use super::DrivenWindow;
use crate::apple::ScrollViewPlace;

impl<A: App> DrivenWindow<A> {
    /// Puts the scroll view `scroller_offset` points from its start, moving as `motion` says, as the platform's scrolling
    /// would, and tells the app where it went as the host's layout pass does. Gives what the app answered.
    ///
    /// Outside a live scroll the clip view holds its bounds inside the document, so an offset past an end puts the
    /// scroll view at that end (`docs/not-yet.md`).
    pub fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        if self.views.scroll_view_scroller != Some(name) {
            return EventOutcome::Ignored;
        }
        self.views.scroll_view.drive_to(scroller_offset, motion);
        let placed = self.views.scroll_view.contentView().bounds().origin.y;
        let place = ScrollViewPlace {
            scroller: name,
            scroller_offset: placed,
            motion,
        };
        self.host.move_scroller(place, self.time)
    }

    /// The scrollers that live, each with where its scroll view is, as its offset and the length that scrolls, in
    /// points.
    pub fn scrollers(&self) -> Vec<Scroller> {
        self.host
            .scrollers()
            .into_iter()
            .filter(|scroller| self.views.scroll_view_scroller == Some(scroller.name))
            .map(|scroller| Scroller {
                scroller_offset: self.views.scroll_view.contentView().bounds().origin.y,
                extent: self.views.document_view.frame().size.height,
                ..scroller
            })
            .collect()
    }
}
