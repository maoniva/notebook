use host_contract::{
    App, EventOutcome, Frame, HostEventKind, HostTime, LaidPlatformView, PlatformView, SlotKey,
};

use super::ScrollerHost;

/// The area whose display list holds a platform view slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotArea {
    /// The app area, under the window's own view.
    App,
    /// The inside of the platform sheet.
    Sheet,
}

/// A view of the platform's at its slot, and the area it lies in.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotInArea {
    /// The area, in whose view the caller places the slot's view.
    pub area: SlotArea,
    /// The view as its slot lays it, with 0 0 at the area's own top left corner, also in the sheet.
    pub slot: LaidPlatformView,
}

#[derive(Debug, Default)]
pub(super) struct SlotsFollowing {
    in_app_area: Vec<LaidPlatformView>,
    in_sheet: Vec<LaidPlatformView>,
}

impl SlotsFollowing {
    pub(super) fn follow(&mut self, frame: &Frame) {
        self.in_app_area = frame.display_list.slots();
        if let Some(sheet) = &frame.sheet {
            self.in_sheet = sheet.display_list.slots();
        }
    }

    pub(super) fn forget_sheet(&mut self) {
        self.in_sheet.clear();
    }

    fn in_area(&self, area: SlotArea) -> &[LaidPlatformView] {
        match area {
            SlotArea::App => &self.in_app_area,
            SlotArea::Sheet => &self.in_sheet,
        }
    }
}

impl<A: App> ScrollerHost<A> {
    /// The slots for the platform's views the last frame laid, each with the area it lies in: the app area's from back
    /// to front, then the sheet's. A frame that drew no sheet leaves the sheet its slots, as it leaves it its picture,
    /// until the app is told that the sheet is gone.
    pub fn slots(&self) -> Vec<SlotInArea> {
        [SlotArea::App, SlotArea::Sheet]
            .into_iter()
            .flat_map(|area| {
                let slots = self.slots.in_area(area).iter();
                slots.map(move |slot| SlotInArea {
                    area,
                    slot: slot.clone(),
                })
            })
            .collect()
    }

    /// The platform's views the host lays by their slots in `area`, among [`Self::slots`], from back to front: all but the
    /// selection views, which the platform places itself.
    pub fn views_in_place(&self, area: SlotArea) -> Vec<LaidPlatformView> {
        (self.slots.in_area(area).iter())
            .filter(|laid| laid.view != PlatformView::SelectionViews)
            .cloned()
            .collect()
    }

    /// Tells the app that the person chose a segment, by its place from 0, in the platform's segmented control at the slot
    /// `control`.
    pub fn choose_platform_segment(
        &mut self,
        control: SlotKey,
        segment: usize,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(
            now,
            HostEventKind::PlatformSegmentChosen { control, segment },
        )
    }
}
