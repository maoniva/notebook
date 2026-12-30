use std::mem::{Discriminant, discriminant};

use drawing_skia::{SplitOntoSurfaces, SurfaceSplitter};
use host_contract::{
    App, Frame, HostState, LaidPlatformView, PasteControl, PlatformView, SegmentedControls, SlotKey,
};

use crate::TestHost;

/// The platform's views at the slots of a frame, and the surfaces its drawing is split onto around them, in the app
/// area and in the sheet.
#[derive(Debug, Default)]
pub struct SlotsLaid {
    splitter: SurfaceSplitter,
    in_app_area: SplitOntoSurfaces,
    in_sheet: SplitOntoSurfaces,
    seen_in_app_area: SlotsSeen,
    seen_in_sheet: SlotsSeen,
}

/// Every slot an area has had, in the order they came.
#[derive(Debug, Default)]
struct SlotsSeen(Vec<(Discriminant<PlatformView>, SlotKey)>);

impl SlotsSeen {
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

    fn numbers_of(&self, views: &[LaidPlatformView]) -> Vec<usize> {
        (views.iter())
            .map(|laid| {
                let kind = discriminant(&laid.view);
                (self.0.iter())
                    .filter(|(seen, _)| *seen == kind)
                    .take_while(|(_, key)| *key != laid.key)
                    .count()
                    + 1
            })
            .collect()
    }
}

impl SlotsLaid {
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
            PlatformView::PasteControl(_) => {
                state.abilities.paste_control == PasteControl::Platform
            }
            PlatformView::SegmentedControl(_) => {
                state.abilities.segmented_controls == SegmentedControls::Platform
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

    /// The number of each of [`Self::last_slots`] among the slots of its kind the app area has had, by the slots' keys:
    /// from 1 in the order they came, so a slot keeps its number once another has gone.
    #[must_use]
    pub fn last_slot_numbers(&self) -> Vec<usize> {
        (self.slots_laid.seen_in_app_area).numbers_of(self.last_slots())
    }

    /// The number of each of [`Self::last_slots_in_sheet`], as [`Self::last_slot_numbers`] gives them for the app area.
    #[must_use]
    pub fn last_slot_numbers_in_sheet(&self) -> Vec<usize> {
        (self.slots_laid.seen_in_sheet).numbers_of(self.last_slots_in_sheet())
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
