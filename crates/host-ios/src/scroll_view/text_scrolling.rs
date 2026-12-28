use objc2::rc::Retained;
use objc2::{DefinedClass, Message};
use objc2_core_foundation::CGPoint;
use objc2_ui_kit::UIScrollView;

use super::HostScrollView;
use super::child_scroll_views::UiKitChildScrollViews;
use crate::edge_scrolling::SeenSpan;
use crate::text_input_place::TextInputPlace;

/// The scroll view that scrolls the text the app takes input for, and the part of it the person sees text in.
pub struct TextScrolling {
    pub scroll_view: Retained<UIScrollView>,
    pub seen: SeenSpan,
}

impl TextScrolling {
    /// How far below the scroll view's top a point of the window lies.
    pub fn distance_from_top(&self, in_window: CGPoint) -> f64 {
        self.scroll_view.convertPoint_fromView(in_window, None).y
            - self.scroll_view.contentOffset().y
    }

    /// Scrolls by `distance` points, down when positive, and no further than the content's ends. It gives how far it
    /// scrolled.
    pub fn scroll_by(&self, distance: f64) -> f64 {
        let offset = self.scroll_view.contentOffset();
        let scrolls = self.scrolls_when_moved_by(distance);
        if scrolls.abs() >= f64::EPSILON {
            let moved_to = CGPoint::new(offset.x, offset.y + scrolls);
            self.scroll_view.setContentOffset_animated(moved_to, false);
        }
        scrolls
    }

    /// How far [`Self::scroll_by`] would scroll now.
    pub fn scrolls_when_moved_by(&self, distance: f64) -> f64 {
        let offset = self.scroll_view.contentOffset().y;
        let shown = self.scroll_view.bounds().size.height;
        let furthest = (self.scroll_view.contentSize().height - shown).max(0.0);
        (offset + distance).clamp(0.0, furthest) - offset
    }
}

impl HostScrollView {
    /// What scrolls the text at `place` now, or `None` for text that does not scroll: in the app area this scroll view,
    /// and in the platform sheet the sheet's scroller the text lies in.
    pub fn text_scrolling(&self, place: TextInputPlace) -> Option<TextScrolling> {
        match place {
            TextInputPlace::AppArea => self
                .with_host(|host, _| self.scrolls_the_text_input(host))
                .filter(|scrolls| *scrolls)
                .map(|_| TextScrolling {
                    scroll_view: Retained::into_super(self.retain()),
                    seen: self.seen_span(),
                }),
            TextInputPlace::SheetArea => self.text_scrolling_in_sheet(),
        }
    }

    fn text_scrolling_in_sheet(&self) -> Option<TextScrolling> {
        let (scroller, area) = self
            .with_host(|host, _| {
                host.scroller_of_text_input_in_sheet()
                    .zip(host.state().sheet)
            })
            .flatten()?;
        let root = self.root()?;
        let keyboard_top = CGPoint::new(0.0, self.ivars().keyboard.top_on_screen());
        let in_sheet = self
            .sheet_view()?
            .convertPoint_fromView(keyboard_top, Some(&root));
        let scroll_view = (self.ivars().children.borrow()).scroll_view_named(scroller.name)?;
        Some(TextScrolling {
            scroll_view,
            seen: SeenSpan::of_sheet_scroller(scroller.region, area, in_sheet.y),
        })
    }
}
