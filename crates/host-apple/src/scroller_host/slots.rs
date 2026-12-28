use host_contract::{App, Frame, PlatformPasteControl, PlatformViewSlot};

use super::ScrollerHost;

/// The area whose display list holds a platform view slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotArea {
    /// The app area, under the window's own view.
    App,
    /// The inside of the platform sheet.
    Sheet,
}

/// A platform view slot and the area it lies in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotInArea {
    /// The area, in whose view the caller places the slot's view.
    pub area: SlotArea,
    /// The slot, with 0 0 at the area's own top left corner, also in the sheet.
    pub slot: PlatformViewSlot,
}

#[derive(Debug, Default)]
pub(super) struct SlotsFollowing {
    in_app_area: Vec<PlatformViewSlot>,
    in_sheet: Vec<PlatformViewSlot>,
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

    fn in_area(&self, area: SlotArea) -> &[PlatformViewSlot] {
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
                slots.map(move |slot| SlotInArea { area, slot: *slot })
            })
            .collect()
    }

    /// Where and how the slot in `area` for the platform's paste control lays it, among [`Self::slots`], or `None`.
    pub fn paste_control(&self, area: SlotArea) -> Option<PlatformPasteControl> {
        (self.slots.in_area(area).iter()).find_map(|slot| match slot {
            PlatformViewSlot::PasteControl(control) => Some(*control),
            PlatformViewSlot::SelectionViews(_) => None,
        })
    }
}
