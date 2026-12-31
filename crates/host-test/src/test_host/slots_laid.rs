use std::mem::{Discriminant, discriminant};

use drawing_skia::{SplitOntoSurfaces, SurfaceSplitter};
use host_contract::{App, Frame, HostState, LaidPlatformView, PlatformView, SlotKey};

use crate::TestHost;

/// The platform's views at the slots of a frame, and the surfaces its drawing is split onto around them, in the app
/// area and in the sheet.
#[derive(Debug, Default)]
pub struct SlotsLaid {
    splitter: SurfaceSplitter,
    in_app_area: SplitOntoSurfaces,
    in_sheet: SplitOntoSurfaces,
    seen_in_app_area: SlotsSeenInOrder,
    seen_in_sheet: SlotsSeenInOrder,
}

#[derive(Debug, Default)]
struct SlotsSeenInOrder(Vec<(Discriminant<PlatformView>, SlotKey)>);

impl SlotsSeenInOrder {
    fn follow(&mut self, views: &[LaidPlatformView]) {
        for (place, laid) in views.iter().enumerate() {
            assert!(
                views[..place].iter().all(|before| before.key != laid.key),
                "the app gave two slots of one area the same key: {laid:?}"
            );
            let slot = (discriminant(&laid.view), laid.key);
            if !self.0.contains(&slot) {
                self.0.push(slot);
            }
        }
    }

    fn numbered(&self, views: &[LaidPlatformView]) -> Vec<NumberedSlot> {
        (views.iter())
            .map(|laid| {
                let kind = discriminant(&laid.view);
                let before = (self.0.iter())
                    .filter(|(seen, _)| *seen == kind)
                    .take_while(|(_, key)| *key != laid.key)
                    .count();
                NumberedSlot {
                    laid: laid.clone(),
                    number: before + 1,
                }
            })
            .collect()
    }
}

/// A view of the platform's at its slot, with the slot's number among those of its kind its area has had.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberedSlot {
    /// The view, as the last frame lays it.
    pub laid: LaidPlatformView,
    /// The number, from 1 in the order the slots came, by their keys, so a slot keeps it once another has gone.
    pub number: usize,
}

impl SlotsLaid {
    /// Numbers the slots of the next sheet from 1 again, as the sheet goes.
    pub fn count_slots_in_sheet_anew(&mut self) {
        self.seen_in_sheet = SlotsSeenInOrder::default();
    }

    /// Lays the slots `frame` holds, on a host in `state`, which must have the view each slot is for.
    ///
    /// # Panics
    ///
    /// When the frame holds a slot for a view of the platform's the host does not lay, or its surfaces break the
    /// rules of `docs/design/native-views.md`, or two slots of one area have the same key.
    pub fn follow(&mut self, frame: &Frame, state: &HostState) {
        self.in_app_area = (self.splitter).split(&frame.display_list, frame.size, frame.scale);
        self.in_sheet = (frame.sheet.as_ref())
            .map(|sheet| (self.splitter).split(&sheet.display_list, sheet.size, frame.scale))
            .unwrap_or_default();
        self.seen_in_app_area.follow(&self.in_app_area.views);
        self.seen_in_sheet.follow(&self.in_sheet.views);
        for split in [&self.in_app_area, &self.in_sheet] {
            check_views(&split.views, state);
            assert!(
                split.faults.is_empty(),
                "the app gave a frame whose surfaces break the rules of docs/design/native-views.md: {:?}",
                split.faults
            );
        }
    }
}

fn check_views(views: &[LaidPlatformView], state: &HostState) {
    for laid in views {
        let has_the_view = match &laid.view {
            PlatformView::SelectionViews => state.abilities.draws_selection,
            PlatformView::PasteControl(_) => state.abilities.paste_control.is_the_platforms(),
            PlatformView::SegmentedControl(_) => {
                state.abilities.segmented_controls.are_the_platforms()
            }
        };
        assert!(
            has_the_view,
            "the app gave a slot for a view of the platform's that this host does not lay: {laid:?}"
        );
    }
}

impl<A: App> TestHost<A> {
    /// The platform's views at the slots of the last frame in the app area, from back to front, where this host lays
    /// them: none before a frame is drawn.
    #[must_use]
    pub fn last_slots(&self) -> &[LaidPlatformView] {
        &self.slots_laid.in_app_area.views
    }

    /// The platform's views at the slots of the last frame in the platform sheet, from back to front, from the sheet's
    /// own top left corner: none for a frame that draws no sheet.
    #[must_use]
    pub fn last_slots_in_sheet(&self) -> &[LaidPlatformView] {
        &self.slots_laid.in_sheet.views
    }

    /// Each of [`Self::last_slots`] with its number.
    #[must_use]
    pub fn last_numbered_slots(&self) -> Vec<NumberedSlot> {
        (self.slots_laid.seen_in_app_area).numbered(self.last_slots())
    }

    /// Each of [`Self::last_slots_in_sheet`] with its number, counted anew for each sheet.
    #[must_use]
    pub fn last_numbered_slots_in_sheet(&self) -> Vec<NumberedSlot> {
        (self.slots_laid.seen_in_sheet).numbered(self.last_slots_in_sheet())
    }

    /// The surfaces the last frame's drawing of the app area is split onto around the platform's views: the main
    /// surface alone, with nothing on it, before a frame is drawn.
    #[must_use]
    pub const fn last_surfaces(&self) -> &SplitOntoSurfaces {
        &self.slots_laid.in_app_area
    }

    /// The surfaces the last frame's drawing of the platform sheet is split onto, in the sheet's own coordinates.
    #[must_use]
    pub const fn last_surfaces_in_sheet(&self) -> &SplitOntoSurfaces {
        &self.slots_laid.in_sheet
    }
}
